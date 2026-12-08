// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless self-test used by the `cleave-selftest` binary and by CI.
//!
//! It exercises the parts of Cleave that do not need a window: diffing,
//! three-way merge, patch parsing, syntax highlighting, directory comparison,
//! encoding detection and (when available) Git and GitHub access.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::diff::{FileDiff, WhitespaceMode};
use crate::filesystem::{CompareOptions, compare_dirs};
use crate::git::GitRepo;
use crate::github::{GitHubClient, RepoSlug, resolve_token};
use crate::merge::{Resolution, merge3};
use crate::patch::parse_patch;
use crate::syntax::{Highlighter, Language, TokenKind};
use crate::text::decode;

#[derive(Clone, Debug)]
pub struct Check {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Fail,
    Skip,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn passed(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == CheckStatus::Pass)
            .count()
    }

    pub fn failed(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == CheckStatus::Fail)
            .count()
    }

    pub fn skipped(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == CheckStatus::Skip)
            .count()
    }

    pub fn is_ok(&self) -> bool {
        self.failed() == 0
    }

    pub fn print(&self) {
        println!("cleave self-test");
        println!("=================");
        for check in &self.checks {
            let tag = match check.status {
                CheckStatus::Pass => "PASS",
                CheckStatus::Fail => "FAIL",
                CheckStatus::Skip => "SKIP",
            };
            println!("[{tag}] {:<28} {}", check.name, check.detail);
        }
        println!();
        println!(
            "{} passed, {} failed, {} skipped",
            self.passed(),
            self.failed(),
            self.skipped()
        );
    }
}

struct Builder {
    report: Report,
}

impl Builder {
    fn new() -> Self {
        Self {
            report: Report::default(),
        }
    }

    fn pass(&mut self, name: &str, detail: impl Into<String>) {
        self.report.checks.push(Check {
            name: name.to_string(),
            status: CheckStatus::Pass,
            detail: detail.into(),
        });
    }

    fn fail(&mut self, name: &str, detail: impl Into<String>) {
        self.report.checks.push(Check {
            name: name.to_string(),
            status: CheckStatus::Fail,
            detail: detail.into(),
        });
    }

    fn skip(&mut self, name: &str, detail: impl Into<String>) {
        self.report.checks.push(Check {
            name: name.to_string(),
            status: CheckStatus::Skip,
            detail: detail.into(),
        });
    }

    fn check(&mut self, name: &str, result: Result<String, String>) {
        match result {
            Ok(detail) => self.pass(name, detail),
            Err(detail) => self.fail(name, detail),
        }
    }
}

/// Run every offline check. When `online` is true, also call the GitHub API
/// using the resolved token and the current repository's origin.
pub fn run(online: bool) -> Report {
    let mut builder = Builder::new();
    test_diff(&mut builder);
    test_merge(&mut builder);
    test_patch(&mut builder);
    test_syntax(&mut builder);
    test_text(&mut builder);
    test_folders(&mut builder);
    test_git(&mut builder);
    test_github(&mut builder, online);
    builder.report
}

fn test_diff(builder: &mut Builder) {
    builder.check(
        "diff: line alignment",
        (|| {
            let diff = FileDiff::new("a\nb\nc\nd\n", "a\nB\nc\nD\n");
            if diff.stats.modified != 2 {
                return Err(format!(
                    "expected 2 modified rows, got {}",
                    diff.stats.modified
                ));
            }
            if diff.hunks.len() != 2 {
                return Err(format!("expected 2 hunks, got {}", diff.hunks.len()));
            }
            if diff.rows.len() != 4 {
                return Err(format!("expected 4 rows, got {}", diff.rows.len()));
            }
            Ok(format!(
                "{} rows, {} hunks",
                diff.rows.len(),
                diff.hunks.len()
            ))
        })(),
    );

    builder.check(
        "diff: word highlights",
        (|| {
            let (left, right) =
                crate::diff::word_diff("let value = compute(a, b);", "let value = compute(a, c);");
            if left.len() != 1 || right.len() != 1 {
                return Err(format!("unexpected spans: {left:?} {right:?}"));
            }
            Ok("one changed token per side".to_string())
        })(),
    );

    builder.check(
        "diff: whitespace filter",
        (|| {
            let diff = FileDiff::new_with_whitespace(
                "let a = 1;\n",
                "let a=1;\n",
                WhitespaceMode::IgnoreAll,
            );
            if !diff.is_identical() {
                return Err(format!("expected equality, got {:?}", diff.stats));
            }
            Ok("all whitespace ignored".to_string())
        })(),
    );

    builder.check(
        "diff: copy hunk",
        (|| {
            let diff = FileDiff::new("a\nb\nc\n", "a\nB\nc\n");
            let (left, right) = crate::diff::copy_hunk(
                &diff.left_lines,
                &diff.right_lines,
                &diff.hunks[0],
                crate::diff::CopyDirection::RightToLeft,
            );
            if left.join("\n") != "a\nB\nc" || right.join("\n") != "a\nB\nc" {
                return Err(format!("unexpected copy result: {left:?} / {right:?}"));
            }
            Ok("replacement copied right to left".to_string())
        })(),
    );

    builder.check(
        "diff: large file",
        (|| {
            let left: String = (0..2000).map(|i| format!("line {i}\n")).collect();
            let right: String = (0..2000)
                .map(|i| {
                    if i % 97 == 0 {
                        format!("changed {i}\n")
                    } else {
                        format!("line {i}\n")
                    }
                })
                .collect();
            let started = SystemTime::now();
            let diff = FileDiff::new(&left, &right);
            let elapsed = started.elapsed().unwrap_or_default();
            if diff.rows.is_empty() {
                return Err("no rows produced".to_string());
            }
            Ok(format!("2000 lines in {} ms", elapsed.as_millis()))
        })(),
    );
}

fn test_merge(builder: &mut Builder) {
    builder.check(
        "merge: clean merge",
        (|| {
            let base: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
            let ours: Vec<String> = ["a", "B", "c"].iter().map(|s| s.to_string()).collect();
            let theirs: Vec<String> = ["a", "b", "C"].iter().map(|s| s.to_string()).collect();
            let result = merge3(&base, &ours, &theirs);
            if !result.is_clean() {
                return Err("expected zero conflicts".to_string());
            }
            let text = result.render(&[]);
            if text != "a\nB\nC\n" {
                return Err(format!("unexpected output {text:?}"));
            }
            Ok("applied both sides".to_string())
        })(),
    );

    builder.check(
        "merge: conflict resolution",
        (|| {
            let base: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
            let ours: Vec<String> = ["a", "ours", "c"].iter().map(|s| s.to_string()).collect();
            let theirs: Vec<String> = ["a", "theirs", "c"].iter().map(|s| s.to_string()).collect();
            let result = merge3(&base, &ours, &theirs);
            if result.conflict_count() != 1 {
                return Err(format!(
                    "expected 1 conflict, got {}",
                    result.conflict_count()
                ));
            }
            let rendered = result.render(&[Some(Resolution::Theirs)]);
            if rendered != "a\ntheirs\nc\n" {
                return Err(format!("unexpected resolution {rendered:?}"));
            }
            Ok("1 conflict, theirs selected".to_string())
        })(),
    );
}

fn test_patch(builder: &mut Builder) {
    builder.check(
        "patch: unified diff parsing",
        (|| {
            let patch =
                "@@ -1,3 +1,4 @@\n fn main() {\n-    old();\n+    new();\n+    more();\n }\n";
            let lines = parse_patch(patch);
            if lines.len() != 6 {
                return Err(format!("expected 6 lines, got {}", lines.len()));
            }
            if lines[2].old_line != Some(2) {
                return Err(format!("wrong old line: {:?}", lines[2].old_line));
            }
            Ok(format!("{} parsed lines", lines.len()))
        })(),
    );
}

fn test_syntax(builder: &mut Builder) {
    builder.check(
        "syntax: rust tokens",
        (|| {
            let mut highlighter = Highlighter::new(Language::Rust);
            let spans = highlighter.highlight(r#"let name = "cleave";"#);
            let has_keyword = spans.iter().any(|span| span.kind == TokenKind::Keyword);
            let has_string = spans.iter().any(|span| span.kind == TokenKind::String);
            if !has_keyword || !has_string {
                return Err(format!("unexpected spans: {spans:?}"));
            }
            Ok(format!("{} spans", spans.len()))
        })(),
    );
}

fn test_text(builder: &mut Builder) {
    builder.check(
        "text: encoding detection",
        (|| {
            let (text, encoding, binary) = decode(&[0xEF, 0xBB, 0xBF, b'h', b'i']);
            if text != "hi" || binary {
                return Err(format!("unexpected decode: {text:?} binary={binary}"));
            }
            let roundtrip = crate::text::encode(&text, encoding);
            let (again, encoding_again, _) = decode(&roundtrip);
            if again != text || encoding_again != encoding {
                return Err("re-encoding did not round-trip".to_string());
            }
            let latin = crate::text::encode("café", crate::text::Encoding::Latin1);
            let (latin_text, latin_binary) =
                crate::text::decode_as(&latin, crate::text::Encoding::Latin1);
            if latin_text != "café" || latin_binary {
                return Err("Latin-1 round-trip failed".to_string());
            }
            Ok(encoding.label().to_string())
        })(),
    );
}

fn test_folders(builder: &mut Builder) {
    builder.check(
        "folders: recursive comparison",
        (|| {
            let root = temp_dir("folders");
            let left = root.join("left");
            let right = root.join("right");
            std::fs::create_dir_all(left.join("nested")).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&right).map_err(|e| e.to_string())?;
            std::fs::write(left.join("same.txt"), b"same").map_err(|e| e.to_string())?;
            std::fs::write(right.join("same.txt"), b"same").map_err(|e| e.to_string())?;
            std::fs::write(left.join("changed.txt"), b"one").map_err(|e| e.to_string())?;
            std::fs::write(right.join("changed.txt"), b"two").map_err(|e| e.to_string())?;
            std::fs::write(left.join("nested/orphan.txt"), b"left").map_err(|e| e.to_string())?;
            let comparison =
                compare_dirs(&left, &right, &CompareOptions::new()).map_err(|e| e.to_string())?;
            let result = (
                comparison.stats.same,
                comparison.stats.modified,
                comparison.stats.left_only,
            );
            let _ = std::fs::remove_dir_all(&root);
            if result != (1, 1, 1) {
                return Err(format!("unexpected stats: {result:?}"));
            }
            Ok(format!(
                "{} entries, {} differences",
                comparison.stats.total,
                comparison.stats.differences()
            ))
        })(),
    );
}

fn test_git(builder: &mut Builder) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Ok(repo) = GitRepo::discover(&cwd) else {
        builder.skip("git: repository", "not inside a git repository");
        builder.skip("git: commit patch", "not inside a git repository");
        return;
    };
    builder.check(
        "git: repository",
        (|| {
            let status = repo.status().map_err(|error| error.to_string())?;
            let log = repo.log(5).map_err(|error| error.to_string())?;
            Ok(format!(
                "{} changes, {} commits on {}",
                status.entries.len(),
                log.len(),
                status.branch.unwrap_or_else(|| "detached".to_string())
            ))
        })(),
    );
    if let Some(head) = repo.head() {
        builder.check(
            "git: commit patch",
            (|| {
                let patch = repo
                    .commit_patch(&head)
                    .ok_or_else(|| "no patch for HEAD".to_string())?;
                if !patch.contains("diff --git") && !patch.contains("@@") {
                    return Err("patch did not look like a diff".to_string());
                }
                Ok(format!(
                    "{} bytes for {}",
                    patch.len(),
                    &head[..8.min(head.len())]
                ))
            })(),
        );
    } else {
        builder.skip("git: commit patch", "repository has no commits");
    }
}

fn test_github(builder: &mut Builder, online: bool) {
    let token = match resolve_token() {
        Ok((token, source)) => {
            builder.pass(
                "github: token discovery",
                format!("{} token via {}", token.len(), source.label()),
            );
            Some(token)
        }
        Err(error) => {
            builder.skip("github: token discovery", error.to_string());
            None
        }
    };
    if !online {
        builder.skip("github: pull requests", "offline check");
        return;
    }
    let Some(token) = token else {
        builder.skip("github: pull requests", "no token");
        return;
    };
    let slug = std::env::current_dir()
        .ok()
        .and_then(|cwd| GitRepo::discover(&cwd).ok())
        .and_then(|repo| repo.remote_url("origin"))
        .and_then(|url| RepoSlug::from_remote(&url));
    let Some(slug) = slug else {
        builder.skip(
            "github: pull requests",
            "current repository has no GitHub origin",
        );
        return;
    };
    let client = GitHubClient::new(token, crate::github::TokenSource::Environment);
    let pulls = match client.list_pull_requests(&slug, "open") {
        Ok(pulls) => {
            builder.pass(
                "github: pull requests",
                format!("{} open pull requests on {slug}", pulls.len()),
            );
            pulls
        }
        Err(error) => {
            builder.fail("github: pull requests", error.to_string());
            return;
        }
    };
    let Some(pr) = pulls.first() else {
        builder.skip("github: pull request files", "no open pull request");
        builder.skip("github: checks", "no open pull request");
        return;
    };
    builder.check(
        "github: pull request files",
        (|| {
            let files = client
                .pull_files(&slug, pr.number)
                .map_err(|error| error.to_string())?;
            let with_patch = files.iter().filter(|file| file.patch.is_some()).count();
            if files.is_empty() {
                return Err(format!("PR #{} returned no files", pr.number));
            }
            Ok(format!(
                "{} files, {} with patches on PR #{}",
                files.len(),
                with_patch,
                pr.number
            ))
        })(),
    );
    builder.check(
        "github: checks",
        (|| {
            let report = client
                .checks(&slug, &pr.head.sha)
                .map_err(|error| error.to_string())?;
            Ok(format!(
                "{} checks, state {:?}",
                report.total(),
                report.state
            ))
        })(),
    );
}

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "cleave-selftest-{label}-{}-{nanos}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&path);
    path
}

/// Helper used by the CLI to locate fixtures relative to the executable.
pub fn fixture(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    path.exists().then_some(path)
}
