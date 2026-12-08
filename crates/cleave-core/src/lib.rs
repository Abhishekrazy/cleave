// SPDX-License-Identifier: GPL-3.0-or-later

//! Cleave core: diff, merge, directory comparison, git and forge integration.
//!
//! The crate is UI-agnostic and has no C dependencies. It uses the system Git
//! executable for repository access and plain HTTPS for GitHub.

pub mod diff;
pub mod filesystem;
pub mod git;
pub mod github;
pub mod merge;
pub mod patch;
pub mod selftest;
pub mod syntax;
pub mod text;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Human readable product tagline used by the UI and the CLI.
pub const TAGLINE: &str = "Split the difference. Keep the good parts.";

pub use diff::{CopyDirection, DiffRow, DiffStats, FileDiff, Hunk, RowKind, WhitespaceMode};
pub use filesystem::{CompareOptions, DirComparison, DirEntryDiff, DirStats, EntryStatus};
pub use git::{GitCommit, GitError, GitRepo, GitStatusEntry};
pub use github::{
    CheckState, ChecksReport, GitHubClient, GitHubError, PullFile, PullRequest, RepoSlug,
};
pub use merge::{Conflict, MergeResult, Resolution, Segment};
pub use syntax::{Language, TokenKind, TokenSpan};
