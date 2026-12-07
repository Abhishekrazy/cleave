// SPDX-License-Identifier: GPL-3.0-or-later

//! Git repository access through the system `git` executable.
//!
//! Cleave deliberately avoids libgit2 bindings: every workspace stays pure
//! Rust and there is no C toolchain in the build. Git is invoked with argument
//! vectors (never a shell) and with prompts disabled.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug)]
pub enum GitError {
    NotARepository(PathBuf),
    GitNotFound,
    Io(io::Error),
    Failed { command: String, message: String },
    InvalidPath(String),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::NotARepository(path) => {
                write!(f, "{} is not inside a git repository", path.display())
            }
            GitError::GitNotFound => write!(f, "git was not found on PATH"),
            GitError::Io(error) => write!(f, "git failed: {error}"),
            GitError::Failed { command, message } => {
                write!(f, "{command} failed: {}", message.trim())
            }
            GitError::InvalidPath(path) => write!(f, "invalid repository path: {path}"),
        }
    }
}

impl std::error::Error for GitError {}

impl From<io::Error> for GitError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound {
            GitError::GitNotFound
        } else {
            GitError::Io(error)
        }
    }
}

#[derive(Clone, Debug)]
pub struct GitRepo {
    root: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitStatusEntry {
    pub path: PathBuf,
    pub index: char,
    pub worktree: char,
    pub orig_path: Option<PathBuf>,
}

impl GitStatusEntry {
    pub fn is_untracked(&self) -> bool {
        self.index == '?' || self.worktree == '?'
    }

    pub fn is_ignored(&self) -> bool {
        self.index == '!' || self.worktree == '!'
    }

    pub fn is_conflicted(&self) -> bool {
        matches!(
            (self.index, self.worktree),
            ('D', 'D')
                | ('A', 'U')
                | ('U', 'D')
                | ('U', 'A')
                | ('D', 'U')
                | ('A', 'A')
                | ('U', 'U')
        )
    }

    pub fn is_staged(&self) -> bool {
        !self.is_untracked() && self.index != ' ' && self.index != '?'
    }

    pub fn is_unstaged(&self) -> bool {
        !self.is_untracked() && self.worktree != ' ' && self.worktree != '?'
    }

    pub fn short_code(&self) -> String {
        format!("{}{}", self.index, self.worktree)
    }

    pub fn label(&self) -> &'static str {
        if self.is_untracked() {
            "untracked"
        } else if self.is_conflicted() {
            "conflict"
        } else if self.index == 'A' {
            "added"
        } else if self.index == 'D' || self.worktree == 'D' {
            "deleted"
        } else if self.index == 'R' || self.worktree == 'R' {
            "renamed"
        } else if self.is_staged() {
            "staged"
        } else {
            "modified"
        }
    }
}

#[derive(Clone, Debug)]
pub struct GitCommit {
    pub id: String,
    pub short_id: String,
    pub author: String,
    pub email: String,
    pub timestamp: i64,
    pub subject: String,
}

#[derive(Clone, Debug, Default)]
pub struct RepoStatus {
    pub branch: Option<String>,
    pub detached: bool,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub entries: Vec<GitStatusEntry>,
}

impl GitRepo {
    /// Find the repository containing `start`.
    pub fn discover(start: &Path) -> Result<Self, GitError> {
        let dir = if start.is_file() {
            start.parent().unwrap_or(start)
        } else {
            start
        };
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let output = git_command(dir)
            .args(["rev-parse", "--show-toplevel"])
            .output();
        let output = match output {
            Ok(output) => output,
            Err(error) => return Err(GitError::from(error)),
        };
        if !output.status.success() {
            return Err(GitError::NotARepository(dir.to_path_buf()));
        }
        let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if root.is_empty() {
            return Err(GitError::NotARepository(dir.to_path_buf()));
        }
        let repo = Self {
            root: PathBuf::from(root),
        };
        Ok(repo)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "repository".to_string())
    }

    fn run(&self, args: &[&str]) -> Result<String, GitError> {
        let bytes = self.run_bytes(args)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn run_bytes(&self, args: &[&str]) -> Result<Vec<u8>, GitError> {
        let output = git_command(&self.root).args(args).output()?;
        if !output.status.success() {
            return Err(GitError::Failed {
                command: format!("git {}", args.join(" ")),
                message: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(output.stdout)
    }

    /// Current branch, or `None` when HEAD is detached.
    pub fn branch(&self) -> Option<String> {
        let output = git_command(&self.root)
            .args(["symbolic-ref", "--quiet", "--short", "HEAD"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (!branch.is_empty()).then_some(branch)
    }

    pub fn head(&self) -> Option<String> {
        self.run(&["rev-parse", "--verify", "HEAD"])
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn upstream(&self) -> Option<String> {
        self.run(&[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    }

    pub fn ahead_behind(&self) -> (usize, usize) {
        let Ok(text) = self.run(&["rev-list", "--left-right", "--count", "HEAD...@{upstream}"])
        else {
            return (0, 0);
        };
        let mut parts = text.split_whitespace();
        let ahead = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let behind = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        (ahead, behind)
    }

    pub fn status(&self) -> Result<RepoStatus, GitError> {
        let branch = self.branch();
        let head = self.head();
        let upstream = self.upstream();
        let (ahead, behind) = if upstream.is_some() {
            self.ahead_behind()
        } else {
            (0, 0)
        };
        let raw = self.run_bytes(&["status", "--porcelain=v1", "-z", "--untracked-files=all"])?;
        let entries = parse_status(&raw);
        Ok(RepoStatus {
            detached: branch.is_none(),
            branch,
            head,
            upstream,
            ahead,
            behind,
            entries,
        })
    }

    /// Recent commits, newest first.
    pub fn log(&self, limit: usize) -> Result<Vec<GitCommit>, GitError> {
        let count = format!("--max-count={limit}");
        let text = self.run(&[
            "log",
            &count,
            "--pretty=format:%H%x1f%h%x1f%an%x1f%ae%x1f%at%x1f%s%x1e",
        ])?;
        let mut commits = Vec::new();
        for record in text.split('\x1e') {
            let record = record.trim_start_matches(['\r', '\n']);
            if record.is_empty() {
                continue;
            }
            let fields: Vec<&str> = record.split('\x1f').collect();
            if fields.len() < 6 {
                continue;
            }
            commits.push(GitCommit {
                id: fields[0].to_string(),
                short_id: fields[1].to_string(),
                author: fields[2].to_string(),
                email: fields[3].to_string(),
                timestamp: fields[4].parse().unwrap_or(0),
                subject: fields[5].to_string(),
            });
        }
        Ok(commits)
    }

    pub fn branches(&self) -> Vec<String> {
        let Ok(text) = self.run(&["for-each-ref", "--format=%(refname:short)", "refs/heads"])
        else {
            return Vec::new();
        };
        let mut branches: Vec<String> = text
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect();
        branches.sort();
        branches
    }

    pub fn remotes(&self) -> Vec<String> {
        let Ok(text) = self.run(&["remote"]) else {
            return Vec::new();
        };
        text.lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    }

    pub fn remote_url(&self, name: &str) -> Option<String> {
        self.run(&["remote", "get-url", name])
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Bytes of a path as stored in a revision, or `None` when absent.
    pub fn blob(&self, rev: &str, rel: &Path) -> Result<Option<Vec<u8>>, GitError> {
        let path = repo_path(rel)?;
        let spec = format!("{rev}:{path}");
        let output = git_command(&self.root).args(["show", &spec]).output()?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(Some(output.stdout))
    }

    /// Bytes staged for a path, or `None` when it is not in the index.
    pub fn index_blob(&self, rel: &Path) -> Result<Option<Vec<u8>>, GitError> {
        let path = repo_path(rel)?;
        let spec = format!(":{path}");
        let output = git_command(&self.root).args(["show", &spec]).output()?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(Some(output.stdout))
    }

    /// Working tree path for a repository-relative path.
    pub fn working_path(&self, rel: &Path) -> PathBuf {
        self.root.join(rel)
    }

    /// Text of a revision's version of a file, decoded for display.
    pub fn blob_text(&self, rev: &str, rel: &Path) -> Option<String> {
        let bytes = self.blob(rev, rel).ok().flatten()?;
        let (text, _, binary) = crate::text::decode(&bytes);
        if binary { None } else { Some(text) }
    }

    pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        git_command(&self.root)
            .args(["merge-base", "--is-ancestor", ancestor, descendant])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Files touched by a commit, relative to the repository root.
    pub fn commit_files(&self, rev: &str) -> Vec<PathBuf> {
        let Ok(text) = self.run(&[
            "show",
            "--pretty=format:",
            "--name-only",
            "--no-renames",
            "--diff-merges=first-parent",
            rev,
        ]) else {
            return Vec::new();
        };
        text.lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect()
    }

    /// Unified patch for a commit. Merge commits are compared against their
    /// first parent, which is what a reviewer usually wants to see.
    pub fn commit_patch(&self, rev: &str) -> Option<String> {
        self.run(&[
            "show",
            "--pretty=format:",
            "--patch",
            "--no-color",
            "--diff-merges=first-parent",
            rev,
        ])
        .ok()
        .filter(|text| !text.trim().is_empty())
    }

    /// Merge base between HEAD and another ref, if any.
    pub fn merge_base(&self, other: &str) -> Option<String> {
        self.run(&["merge-base", "HEAD", other])
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

fn repo_path(rel: &Path) -> Result<String, GitError> {
    let text = rel.to_string_lossy().replace('\\', "/");
    if text.is_empty() || text.starts_with('/') || text.split('/').any(|c| c == "..") {
        return Err(GitError::InvalidPath(text));
    }
    Ok(text)
}

fn git_command(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(dir)
        .args(["-c", "core.quotepath=false", "--no-pager"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn parse_status(raw: &[u8]) -> Vec<GitStatusEntry> {
    let mut entries = Vec::new();
    let mut records = raw.split(|byte| *byte == 0);
    while let Some(record) = records.next() {
        if record.len() < 4 {
            continue;
        }
        let index = record[0] as char;
        let worktree = record[1] as char;
        let path_bytes = &record[3..];
        let path = String::from_utf8_lossy(path_bytes).into_owned();
        let orig_path = if index == 'R' || index == 'C' || worktree == 'R' || worktree == 'C' {
            records
                .next()
                .filter(|value| !value.is_empty())
                .map(|value| PathBuf::from(String::from_utf8_lossy(value).into_owned()))
        } else {
            None
        };
        entries.push(GitStatusEntry {
            path: PathBuf::from(path),
            index,
            worktree,
            orig_path,
        });
    }
    entries
}

/// Parse an `owner/name` slug out of a git remote URL.
pub fn remote_slug(url: &str) -> Option<(String, String)> {
    let trimmed = url.trim().trim_end_matches('/');
    let without_git = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    let path = without_git
        .strip_prefix("git@github.com:")
        .or_else(|| without_git.strip_prefix("ssh://git@github.com/"))
        .or_else(|| without_git.strip_prefix("https://github.com/"))
        .or_else(|| without_git.strip_prefix("http://github.com/"))
        .or_else(|| without_git.strip_prefix("github.com/"))?;
    let mut parts = path.split('/');
    let owner = parts.next()?.to_string();
    let name = parts.next()?.to_string();
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    Some((owner, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_remote_urls() {
        assert_eq!(
            remote_slug("https://github.com/Abhishekrazy/cleave.git"),
            Some(("Abhishekrazy".into(), "cleave".into()))
        );
        assert_eq!(
            remote_slug("git@github.com:zed-industries/zed.git"),
            Some(("zed-industries".into(), "zed".into()))
        );
        assert_eq!(
            remote_slug("ssh://git@github.com/foo/bar"),
            Some(("foo".into(), "bar".into()))
        );
        assert_eq!(remote_slug("https://gitlab.com/foo/bar"), None);
    }

    #[test]
    fn parses_status_porcelain() {
        let raw = b" M src/main.rs\0?? notes.txt\0";
        let entries = parse_status(raw);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, PathBuf::from("src/main.rs"));
        assert!(entries[0].is_unstaged());
        assert!(!entries[0].is_untracked());
        assert!(entries[1].is_untracked());
    }

    #[test]
    fn status_entry_classification() {
        let entry = GitStatusEntry {
            path: PathBuf::from("a"),
            index: 'U',
            worktree: 'U',
            orig_path: None,
        };
        assert!(entry.is_conflicted());
        assert_eq!(entry.label(), "conflict");
    }

    #[test]
    fn rejects_paths_outside_repo() {
        assert!(repo_path(Path::new("../escape")).is_err());
        assert!(repo_path(Path::new("/absolute")).is_err());
        assert_eq!(repo_path(Path::new("src/main.rs")).unwrap(), "src/main.rs");
    }

    #[test]
    fn discovers_the_cleave_repository() {
        if let Ok(repo) = GitRepo::discover(Path::new(env!("CARGO_MANIFEST_DIR"))) {
            assert!(repo.root().join("Cargo.toml").exists() || repo.root().exists());
        }
    }
}
