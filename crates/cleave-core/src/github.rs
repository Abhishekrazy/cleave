// SPDX-License-Identifier: GPL-3.0-or-later

//! GitHub REST integration: pull requests, changed files and checks.
//!
//! A token is resolved from the environment, from `gh auth token` when the
//! GitHub CLI is installed, or from `~/.cleave/token`. Requests run on
//! background threads in the UI, so every call here is blocking but short.

use std::fmt;
use std::process::Command;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::git::remote_slug;

const USER_AGENT: &str = "cleave/0.1 (+https://github.com/Abhishekrazy/cleave)";
const API_ROOT: &str = "https://api.github.com";

#[derive(Debug)]
pub enum GitHubError {
    NoToken,
    Unauthorized,
    Forbidden(String),
    NotFound,
    RateLimited,
    Network(String),
    Api(String),
    Json(String),
}

impl fmt::Display for GitHubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitHubError::NoToken => write!(
                f,
                "no GitHub token. Set GITHUB_TOKEN, sign in with `gh auth login`, or write a token to ~/.cleave/token"
            ),
            GitHubError::Unauthorized => write!(f, "GitHub rejected the token (401)"),
            GitHubError::Forbidden(message) => {
                if message.to_lowercase().contains("rate limit") {
                    write!(f, "GitHub rate limit reached; try again later")
                } else {
                    write!(f, "GitHub refused the request: {message}")
                }
            }
            GitHubError::NotFound => write!(f, "not found on GitHub"),
            GitHubError::RateLimited => write!(f, "GitHub rate limit reached"),
            GitHubError::Network(message) => write!(f, "network error: {message}"),
            GitHubError::Api(message) => write!(f, "GitHub API error: {message}"),
            GitHubError::Json(message) => write!(f, "unexpected GitHub response: {message}"),
        }
    }
}

impl std::error::Error for GitHubError {}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RepoSlug {
    pub owner: String,
    pub name: String,
}

impl RepoSlug {
    pub fn new(owner: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            owner: owner.into(),
            name: name.into(),
        }
    }

    pub fn from_remote(url: &str) -> Option<Self> {
        let (owner, name) = remote_slug(url)?;
        Some(Self { owner, name })
    }
}

impl fmt::Display for RepoSlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct User {
    pub login: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Branch {
    #[serde(rename = "ref")]
    pub git_ref: String,
    #[serde(default)]
    pub sha: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    pub state: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub merged: bool,
    #[serde(default)]
    pub mergeable: Option<bool>,
    #[serde(default)]
    pub mergeable_state: Option<String>,
    pub user: User,
    pub head: Branch,
    pub base: Branch,
    pub html_url: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub additions: Option<u64>,
    #[serde(default)]
    pub deletions: Option<u64>,
    #[serde(default)]
    pub changed_files: Option<u64>,
    #[serde(default)]
    pub comments: Option<u64>,
    #[serde(default)]
    pub commits: Option<u64>,
}

impl PullRequest {
    pub fn stats_label(&self) -> String {
        let additions = self.additions.unwrap_or(0);
        let deletions = self.deletions.unwrap_or(0);
        let files = self.changed_files.unwrap_or(0);
        if self.additions.is_none() && self.deletions.is_none() {
            format!("{files} files")
        } else {
            format!("+{additions} −{deletions} · {files} files")
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct PullFile {
    pub filename: String,
    #[serde(default)]
    pub previous_filename: Option<String>,
    pub status: String,
    #[serde(default)]
    pub additions: u64,
    #[serde(default)]
    pub deletions: u64,
    #[serde(default)]
    pub changes: u64,
    #[serde(default)]
    pub patch: Option<String>,
    #[serde(default)]
    pub blob_url: Option<String>,
    #[serde(default)]
    pub raw_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CheckRun {
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub conclusion: Option<String>,
    #[serde(default)]
    pub html_url: Option<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct CheckRunsResponse {
    #[serde(default)]
    check_runs: Vec<CheckRun>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CommitStatus {
    pub context: String,
    pub state: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub target_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct CombinedStatus {
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub statuses: Vec<CommitStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Success,
    Failure,
    Pending,
    Neutral,
}

impl CheckState {
    pub fn label(&self) -> &'static str {
        match self {
            CheckState::Success => "passing",
            CheckState::Failure => "failing",
            CheckState::Pending => "running",
            CheckState::Neutral => "neutral",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChecksReport {
    pub state: Option<CheckState>,
    pub checks: Vec<CheckRun>,
    pub statuses: Vec<CommitStatus>,
}

impl ChecksReport {
    pub fn failed(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| {
                matches!(
                    check.conclusion.as_deref(),
                    Some("failure") | Some("timed_out") | Some("action_required")
                )
            })
            .count()
            + self
                .statuses
                .iter()
                .filter(|status| status.state == "failure" || status.state == "error")
                .count()
    }

    pub fn pending(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status != "completed")
            .count()
    }

    pub fn total(&self) -> usize {
        self.checks.len() + self.statuses.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenSource {
    Environment,
    GhCli,
    ConfigFile,
}

impl TokenSource {
    pub fn label(&self) -> &'static str {
        match self {
            TokenSource::Environment => "GITHUB_TOKEN",
            TokenSource::GhCli => "gh auth",
            TokenSource::ConfigFile => "~/.cleave/token",
        }
    }
}

pub struct GitHubClient {
    token: String,
    source: TokenSource,
    agent: ureq::Agent,
    base: String,
}

impl GitHubClient {
    pub fn new(token: impl Into<String>, source: TokenSource) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .build();
        Self {
            token: token.into(),
            source,
            agent,
            base: API_ROOT.to_string(),
        }
    }

    /// Resolve a token from the environment, the GitHub CLI, or the config file.
    pub fn connect() -> Result<(Self, User), GitHubError> {
        let (token, source) = resolve_token()?;
        let client = Self::new(token, source);
        let user = client.viewer()?;
        Ok((client, user))
    }

    pub fn source(&self) -> TokenSource {
        self.source
    }

    pub fn viewer(&self) -> Result<User, GitHubError> {
        self.get_json("/user")
    }

    pub fn list_pull_requests(
        &self,
        repo: &RepoSlug,
        state: &str,
    ) -> Result<Vec<PullRequest>, GitHubError> {
        let path = format!(
            "/repos/{}/{}/pulls?state={state}&per_page=100&sort=updated&direction=desc",
            repo.owner, repo.name
        );
        let mut pulls: Vec<PullRequest> = self.get_json(&path)?;
        pulls.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(pulls)
    }

    pub fn pull_request(&self, repo: &RepoSlug, number: u64) -> Result<PullRequest, GitHubError> {
        self.get_json(&format!(
            "/repos/{}/{}/pulls/{number}",
            repo.owner, repo.name
        ))
    }

    pub fn pull_files(&self, repo: &RepoSlug, number: u64) -> Result<Vec<PullFile>, GitHubError> {
        let mut files = Vec::new();
        for page in 1..=3 {
            let path = format!(
                "/repos/{}/{}/pulls/{number}/files?per_page=100&page={page}",
                repo.owner, repo.name
            );
            let batch: Vec<PullFile> = self.get_json(&path)?;
            let count = batch.len();
            files.extend(batch);
            if count < 100 {
                break;
            }
        }
        Ok(files)
    }

    pub fn checks(&self, repo: &RepoSlug, git_ref: &str) -> Result<ChecksReport, GitHubError> {
        let check_runs: CheckRunsResponse = self.get_json(&format!(
            "/repos/{}/{}/commits/{git_ref}/check-runs?per_page=100",
            repo.owner, repo.name
        ))?;
        let status: CombinedStatus = self.get_json(&format!(
            "/repos/{}/{}/commits/{git_ref}/status",
            repo.owner, repo.name
        ))?;
        let state = derive_state(&check_runs.check_runs, &status);
        Ok(ChecksReport {
            state,
            checks: check_runs.check_runs,
            statuses: status.statuses,
        })
    }

    /// Whether the token can read a repository (used before enabling a tab).
    pub fn repository(&self, repo: &RepoSlug) -> Result<Repository, GitHubError> {
        self.get_json(&format!("/repos/{}/{}", repo.owner, repo.name))
    }

    fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, GitHubError> {
        let url = format!("{}{}", self.base, path);
        let response = self
            .agent
            .get(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Accept", "application/vnd.github+json")
            .set("X-GitHub-Api-Version", "2022-11-28")
            .call();
        match response {
            Ok(response) => {
                let body = response
                    .into_string()
                    .map_err(|error| GitHubError::Network(error.to_string()))?;
                serde_json::from_str(&body).map_err(|error| GitHubError::Json(error.to_string()))
            }
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                let message = extract_message(&body);
                match code {
                    401 => Err(GitHubError::Unauthorized),
                    403 => {
                        if body.to_lowercase().contains("rate limit") {
                            Err(GitHubError::RateLimited)
                        } else {
                            Err(GitHubError::Forbidden(message))
                        }
                    }
                    404 => Err(GitHubError::NotFound),
                    _ => Err(GitHubError::Api(format!("HTTP {code}: {message}"))),
                }
            }
            Err(error) => Err(GitHubError::Network(error.to_string())),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Repository {
    pub name: String,
    pub full_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub default_branch: String,
    #[serde(default)]
    pub stargazers_count: u64,
    #[serde(default)]
    pub open_issues_count: u64,
    #[serde(default)]
    pub html_url: String,
}

fn extract_message(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(|m| m.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.chars().take(200).collect())
}

fn derive_state(checks: &[CheckRun], status: &CombinedStatus) -> Option<CheckState> {
    if checks.is_empty() && status.statuses.is_empty() {
        return None;
    }
    let mut pending = false;
    for check in checks {
        if check.status != "completed" {
            pending = true;
            continue;
        }
        if matches!(
            check.conclusion.as_deref(),
            Some("failure") | Some("timed_out") | Some("action_required")
        ) {
            return Some(CheckState::Failure);
        }
    }
    if status.state == "failure" || status.state == "error" {
        return Some(CheckState::Failure);
    }
    if pending || status.state == "pending" {
        return Some(CheckState::Pending);
    }
    if status.state == "success" || checks.iter().all(|c| c.conclusion.is_some()) {
        return Some(CheckState::Success);
    }
    Some(CheckState::Neutral)
}

/// Resolve a token without touching the network.
pub fn resolve_token() -> Result<(String, TokenSource), GitHubError> {
    for key in ["GITHUB_TOKEN", "GH_TOKEN", "CLEAVE_GITHUB_TOKEN"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_string();
            if !value.is_empty() {
                return Ok((value, TokenSource::Environment));
            }
        }
    }
    if let Some(token) = gh_token()
        && !token.trim().is_empty()
    {
        return Ok((token.trim().to_string(), TokenSource::GhCli));
    }
    if let Some(token) = config_token()
        && !token.trim().is_empty()
    {
        return Ok((token.trim().to_string(), TokenSource::ConfigFile));
    }
    Err(GitHubError::NoToken)
}

fn gh_token() -> Option<String> {
    #[allow(clippy::disallowed_methods)]
    let mut command = Command::new("gh");
    command
        .args(["auth", "token"])
        .env("GH_PROMPT_DISABLED", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn config_token() -> Option<String> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let path = std::path::PathBuf::from(home).join(".cleave").join("token");
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_from_remote() {
        let slug = RepoSlug::from_remote("https://github.com/Abhishekrazy/cleave.git").unwrap();
        assert_eq!(slug.to_string(), "Abhishekrazy/cleave");
    }

    #[test]
    fn message_extraction() {
        assert_eq!(
            extract_message(r#"{"message":"Bad credentials"}"#),
            "Bad credentials"
        );
        assert_eq!(extract_message("plain text"), "plain text");
    }

    #[test]
    fn derives_check_state() {
        let check = |status: &str, conclusion: Option<&str>| CheckRun {
            name: "ci".into(),
            status: status.into(),
            conclusion: conclusion.map(str::to_string),
            html_url: None,
            started_at: None,
            completed_at: None,
        };
        let empty_status = CombinedStatus {
            state: String::new(),
            statuses: vec![],
        };
        assert_eq!(derive_state(&[], &empty_status), None);
        assert_eq!(
            derive_state(&[check("completed", Some("success"))], &empty_status),
            Some(CheckState::Success)
        );
        assert_eq!(
            derive_state(&[check("completed", Some("failure"))], &empty_status),
            Some(CheckState::Failure)
        );
        assert_eq!(
            derive_state(&[check("in_progress", None)], &empty_status),
            Some(CheckState::Pending)
        );
    }
}
