// SPDX-License-Identifier: GPL-3.0-or-later

//! Application state and the root view.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui::{Context, Div, FocusHandle, KeyDownEvent, SharedString, Window, div, prelude::*, px};

use cleave_core::diff::CopyDirection;
use cleave_core::filesystem::DirComparison;
use cleave_core::git::GitStatusEntry;
use cleave_core::github::{ChecksReport, PullFile, PullRequest, RepoSlug, User};
use cleave_core::merge::Resolution;

use crate::settings::Settings;
use crate::theme::{FONT_CODE, FONT_UI, Theme, ThemeMode};
use crate::ui::{ButtonKind, InputOutcome, InputState, badge, button};
use crate::views;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Files,
    Folders,
    Git,
    GitHub,
}

impl Mode {
    pub fn label(&self) -> &'static str {
        match self {
            Mode::Files => "Files",
            Mode::Folders => "Folders",
            Mode::Git => "Git",
            Mode::GitHub => "GitHub",
        }
    }

    pub const ALL: [Mode; 4] = [Mode::Files, Mode::Folders, Mode::Git, Mode::GitHub];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    FileLeft,
    FileRight,
    FileBase,
    FolderLeft,
    FolderRight,
    FolderFilter,
    GitPath,
    GithubFilter,
    NewFilter,
    GotoLine,
    Find,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefsTab {
    Editor,
    Folders,
    FileFilters,
    TextFilters,
}

impl PrefsTab {
    pub const ALL: [PrefsTab; 4] = [
        PrefsTab::Editor,
        PrefsTab::Folders,
        PrefsTab::FileFilters,
        PrefsTab::TextFilters,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            PrefsTab::Editor => "Editor",
            PrefsTab::Folders => "Folder Comparisons",
            PrefsTab::FileFilters => "File Filters",
            PrefsTab::TextFilters => "Text Filters",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusMenu {
    Display,
    Encoding,
    Syntax,
    Goto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Success,
    Error,
}

pub struct Status {
    pub text: String,
    pub kind: StatusKind,
}

impl Status {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: StatusKind::Info,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: StatusKind::Error,
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: StatusKind::Success,
        }
    }
}

pub struct FilesState {
    pub left: InputState,
    pub right: InputState,
    pub base: InputState,
    pub merge: bool,
    pub loaded: Option<crate::views::files::LoadedDiff>,
    pub merged: Option<crate::views::files::LoadedMerge>,
    pub error: Option<String>,
    pub current_hunk: usize,
    pub current_conflict: usize,
    pub scroll: gpui::UniformListScrollHandle,
    pub wrap_scroll: gpui::ScrollHandle,
    pub h_offset: f32,
    pub pane_ratio: f32,
    pub path_mode: bool,
}

pub struct FoldersState {
    pub left: InputState,
    pub right: InputState,
    pub filter: InputState,
    pub comparison: Option<DirComparison>,
    pub only_differences: bool,
    pub error: Option<String>,
}

pub struct LoadedRepo {
    pub root: PathBuf,
    pub slug: Option<RepoSlug>,
    pub remote: Option<String>,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub entries: Vec<GitStatusEntry>,
    pub commits: Vec<cleave_core::git::GitCommit>,
}

pub struct GitState {
    pub path: InputState,
    pub loaded: Option<LoadedRepo>,
    pub error: Option<String>,
}

pub struct PrDetail {
    pub pr: PullRequest,
    pub files: Vec<PullFile>,
    pub checks: Option<ChecksReport>,
    pub selected_file: Option<usize>,
}

pub struct GithubState {
    pub filter: InputState,
    pub user: Option<User>,
    pub token_error: Option<String>,
    pub repo: Option<RepoSlug>,
    pub pulls: Vec<PullRequest>,
    pub loading: bool,
    pub error: Option<String>,
    pub selected: Option<usize>,
    pub detail: Option<PrDetail>,
    pub detail_loading: bool,
    pub last_loaded: Option<SystemTime>,
}

pub struct CleaveApp {
    pub theme: Theme,
    pub mode: Mode,
    pub files: FilesState,
    pub folders: FoldersState,
    pub git: GitState,
    pub github: GithubState,
    pub status: Status,
    pub root_focus: FocusHandle,
    pub pending_github: bool,
    pub settings: Settings,
    pub prefs_open: bool,
    pub prefs_tab: PrefsTab,
    pub shortcuts_open: bool,
    pub status_menu: Option<StatusMenu>,
    pub new_filter: InputState,
    pub goto_line: InputState,
    pub current_line: usize,
    pub app_menu_open: bool,
    pub about_open: bool,
    pub find_open: bool,
    pub find_query: InputState,
    pub find_matches: Vec<usize>,
    pub find_index: usize,
    pub close_dialog_open: bool,
    pub remember_session: bool,
    pub force_close: bool,
}

impl CleaveApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let theme_mode = settings.theme;
        let mut app = Self {
            theme: theme_mode.theme(),
            mode: Mode::Files,
            files: FilesState {
                left: InputState::new(cx.focus_handle(), "Path to the left file"),
                right: InputState::new(cx.focus_handle(), "Path to the right file"),
                base: InputState::new(cx.focus_handle(), "Path to the common ancestor"),
                merge: false,
                loaded: None,
                merged: None,
                error: None,
                current_hunk: 0,
                current_conflict: 0,
                scroll: gpui::UniformListScrollHandle::new(),
                wrap_scroll: gpui::ScrollHandle::new(),
                h_offset: 0.0,
                pane_ratio: 0.5,
                path_mode: false,
            },
            folders: FoldersState {
                left: InputState::new(cx.focus_handle(), "Left folder"),
                right: InputState::new(cx.focus_handle(), "Right folder"),
                filter: InputState::new(cx.focus_handle(), "Filter files"),
                comparison: None,
                only_differences: true,
                error: None,
            },
            git: GitState {
                path: InputState::new(cx.focus_handle(), "Repository or any path inside it"),
                loaded: None,
                error: None,
            },
            github: GithubState {
                filter: InputState::new(cx.focus_handle(), "Filter pull requests"),
                user: None,
                token_error: None,
                repo: None,
                pulls: Vec::new(),
                loading: false,
                error: None,
                selected: None,
                detail: None,
                detail_loading: false,
                last_loaded: None,
            },
            status: Status::info("Ready"),
            root_focus: cx.focus_handle(),
            pending_github: false,
            settings,
            prefs_open: false,
            prefs_tab: PrefsTab::Editor,
            shortcuts_open: false,
            status_menu: None,
            new_filter: InputState::new(cx.focus_handle(), "*.tmp"),
            goto_line: InputState::new(cx.focus_handle(), "Line number"),
            current_line: 1,
            app_menu_open: false,
            about_open: false,
            find_open: false,
            find_query: InputState::new(cx.focus_handle(), "Find in diff"),
            find_matches: Vec::new(),
            find_index: 0,
            close_dialog_open: false,
            remember_session: true,
            force_close: false,
        };
        app.detect_initial_repo(cx);
        app.apply_cli(cx);
        app
    }

    fn detect_initial_repo(&mut self, _cx: &mut Context<Self>) {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let args: Vec<String> = std::env::args().collect();
        let start = args
            .iter()
            .position(|arg| arg == "--repo")
            .and_then(|index| args.get(index + 1))
            .map(PathBuf::from)
            .or_else(|| {
                args.iter()
                    .skip(1)
                    .find(|arg| !arg.starts_with('-'))
                    .map(PathBuf::from)
            })
            .filter(|path| path.exists())
            .unwrap_or(cwd);
        self.git.path.set(start.to_string_lossy().to_string());
        if let Ok(repo) = cleave_core::git::GitRepo::discover(&start) {
            self.load_repo(repo.root().to_path_buf());
        }
    }

    pub fn apply_cli(&mut self, _cx: &mut Context<Self>) {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let folders = args.iter().any(|arg| arg == "--folders");
        let merge = args.iter().any(|arg| arg == "--merge");
        let repo_arg = args
            .iter()
            .position(|arg| arg == "--repo")
            .and_then(|index| args.get(index + 1))
            .map(|path| path.trim_matches('"').to_string());
        let paths: Vec<String> = {
            let mut paths = Vec::new();
            let mut index = 0;
            while index < args.len() {
                match args[index].as_str() {
                    "--repo" => {
                        index += 2;
                        continue;
                    }
                    "--folders" | "--merge" | "--github" => {
                        index += 1;
                        continue;
                    }
                    value if value.starts_with('-') => {
                        index += 1;
                        continue;
                    }
                    value => {
                        paths.push(value.trim_matches('"').to_string());
                        index += 1;
                    }
                }
            }
            paths
        };
        if folders {
            if paths.len() >= 2 {
                self.folders.left.set(paths[0].clone());
                self.folders.right.set(paths[1].clone());
                self.mode = Mode::Folders;
                self.compare_folders();
            } else {
                self.mode = Mode::Folders;
            }
            return;
        }
        if let Some(path) = repo_arg {
            self.load_repo(PathBuf::from(path));
            if args.iter().any(|arg| arg == "--github") {
                self.mode = Mode::GitHub;
                self.pending_github = true;
            } else {
                self.mode = Mode::Git;
            }
            return;
        }
        if args.iter().any(|arg| arg == "--github") {
            self.mode = Mode::GitHub;
            self.pending_github = true;
            return;
        }
        if merge {
            if paths.len() >= 3 {
                self.files.merge = true;
                self.files.base.set(paths[0].clone());
                self.files.left.set(paths[1].clone());
                self.files.right.set(paths[2].clone());
                self.merge_files();
            } else {
                self.files.merge = true;
            }
            return;
        }
        if paths.len() >= 2 {
            self.files.left.set(paths[0].clone());
            self.files.right.set(paths[1].clone());
            self.compare_files();
        }
        if args.iter().any(|arg| arg == "--folders") {
            self.mode = Mode::Folders;
        }
    }

    pub fn set_status(&mut self, status: Status, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    pub fn save_settings(&self) {
        let _ = self.settings.save();
    }

    pub fn apply_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.settings.theme = mode;
        self.theme = mode.theme();
        self.save_settings();
        cx.notify();
    }

    pub fn add_filter(&mut self, cx: &mut Context<Self>) {
        let pattern = self.new_filter.trimmed().to_string();
        if pattern.is_empty() {
            return;
        }
        if !self
            .settings
            .folders
            .filters
            .iter()
            .any(|rule| rule.pattern == pattern)
        {
            self.settings
                .folders
                .filters
                .push(crate::settings::FilterRule::new(pattern.clone()));
            self.save_settings();
            self.status = Status::success(format!("Added filter {pattern}"));
        }
        self.new_filter.clear();
        cx.notify();
    }

    pub fn go_to_line(&mut self, cx: &mut Context<Self>) {
        let Ok(line) = self.goto_line.trimmed().parse::<usize>() else {
            self.status = Status::error("Enter a valid line number");
            cx.notify();
            return;
        };
        let Some(loaded) = self.files.loaded.as_ref() else {
            return;
        };
        let row = loaded
            .diff
            .rows
            .iter()
            .position(|row| {
                row.left.is_some_and(|index| index + 1 >= line)
                    || row.right.is_some_and(|index| index + 1 >= line)
            })
            .unwrap_or(loaded.diff.rows.len().saturating_sub(1));
        self.files
            .scroll
            .scroll_to_item(row, gpui::ScrollStrategy::Top);
        self.current_line = line;
        self.status = Status::info(format!("Line {line}"));
        self.status_menu = None;
        cx.notify();
    }

    /// Work that needs the window to exist: deferred network connections and
    /// other one-shot startup effects.
    pub fn after_window(&mut self, cx: &mut Context<Self>) {
        if self.pending_github {
            self.pending_github = false;
            self.connect_github(cx);
        }
        self.restore_session(cx);
    }

    pub fn input(&self, field: Field) -> &InputState {
        match field {
            Field::FileLeft => &self.files.left,
            Field::FileRight => &self.files.right,
            Field::FileBase => &self.files.base,
            Field::FolderLeft => &self.folders.left,
            Field::FolderRight => &self.folders.right,
            Field::FolderFilter => &self.folders.filter,
            Field::GitPath => &self.git.path,
            Field::GithubFilter => &self.github.filter,
            Field::NewFilter => &self.new_filter,
            Field::GotoLine => &self.goto_line,
            Field::Find => &self.find_query,
        }
    }

    pub fn input_mut(&mut self, field: Field) -> &mut InputState {
        match field {
            Field::FileLeft => &mut self.files.left,
            Field::FileRight => &mut self.files.right,
            Field::FileBase => &mut self.files.base,
            Field::FolderLeft => &mut self.folders.left,
            Field::FolderRight => &mut self.folders.right,
            Field::FolderFilter => &mut self.folders.filter,
            Field::GitPath => &mut self.git.path,
            Field::GithubFilter => &mut self.github.filter,
            Field::NewFilter => &mut self.new_filter,
            Field::GotoLine => &mut self.goto_line,
            Field::Find => &mut self.find_query,
        }
    }

    pub fn handle_field_key(
        &mut self,
        field: Field,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if field == Field::Find && event.keystroke.key == "escape" {
            self.find_open = false;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        let outcome = {
            let input = self.input_mut(field);
            input.handle_key(event, cx)
        };
        match outcome {
            InputOutcome::Changed => {
                if field == Field::Find {
                    self.refresh_find();
                }
                cx.notify();
            }
            InputOutcome::Submit => match field {
                Field::FileBase => {
                    self.merge_files();
                }
                Field::FileLeft | Field::FileRight => {
                    if self.files.merge {
                        self.merge_files();
                    } else {
                        self.compare_files();
                    }
                }
                Field::FolderLeft | Field::FolderRight => self.compare_folders(),
                Field::FolderFilter => cx.notify(),
                Field::GitPath => self.open_repo_from_field(window, cx),
                Field::GithubFilter => cx.notify(),
                Field::NewFilter => self.add_filter(cx),
                Field::GotoLine => self.go_to_line(cx),
                Field::Find => self.find_next(),
            },
            InputOutcome::Unchanged => {}
        }
        cx.stop_propagation();
    }

    pub fn swap_files(&mut self, cx: &mut Context<Self>) {
        let left = self.files.left.value.clone();
        let right = self.files.right.value.clone();
        self.files.left.set(right);
        self.files.right.set(left);
        if self.files.loaded.is_some() {
            self.compare_files();
        }
        cx.notify();
    }

    pub fn clear_files(&mut self, cx: &mut Context<Self>) {
        self.files.left.clear();
        self.files.right.clear();
        self.files.base.clear();
        self.files.loaded = None;
        self.files.merged = None;
        self.files.error = None;
        self.files.current_hunk = 0;
        self.set_status(Status::info("Cleared"), cx);
    }

    pub fn compare_files(&mut self) {
        let left = self.files.left.trimmed().to_string();
        let right = self.files.right.trimmed().to_string();
        if left.is_empty() && right.is_empty() {
            self.files.error = Some("Enter at least one file path".to_string());
            self.files.loaded = None;
            return;
        }
        let left_path = (!left.is_empty()).then(|| PathBuf::from(&left));
        let right_path = (!right.is_empty()).then(|| PathBuf::from(&right));
        self.files.path_mode = false;
        match views::files::load_diff_with_mode(
            left_path.as_deref(),
            right_path.as_deref(),
            self.settings.compare.whitespace.to_mode(),
        ) {
            Ok(loaded) => {
                let changed = loaded.diff.stats.changed();
                self.files.error = None;
                self.files.loaded = Some(loaded);
                self.files.merged = None;
                self.files.current_hunk = 0;
                self.files.h_offset = 0.0;
                self.files.wrap_scroll.scroll_to_item(0);
                self.status = Status::info(if changed == 0 {
                    "Files are identical".to_string()
                } else {
                    format!("{changed} changed lines")
                });
            }
            Err(error) => {
                self.files.error = Some(error);
                self.files.loaded = None;
            }
        }
    }

    pub fn merge_files(&mut self) {
        let base = self.files.base.trimmed().to_string();
        let ours = self.files.left.trimmed().to_string();
        let theirs = self.files.right.trimmed().to_string();
        if base.is_empty() || ours.is_empty() || theirs.is_empty() {
            self.files.error = Some("Base, ours and theirs paths are all required".to_string());
            self.files.merged = None;
            return;
        }
        match views::files::load_merge(&base, &ours, &theirs) {
            Ok(merge) => {
                let count = merge.result.conflict_count();
                self.files.error = None;
                self.files.current_conflict = 0;
                self.files.merged = Some(merge);
                self.files.loaded = None;
                self.status = Status::info(if count == 0 {
                    "Clean merge".to_string()
                } else {
                    format!("{count} conflicts to resolve")
                });
            }
            Err(error) => {
                self.files.error = Some(error);
                self.files.merged = None;
            }
        }
    }

    pub fn set_resolution(
        &mut self,
        conflict: usize,
        resolution: Option<Resolution>,
        cx: &mut Context<Self>,
    ) {
        if let Some(merge) = self.files.merged.as_mut()
            && let Some(slot) = merge.resolutions.get_mut(conflict)
        {
            *slot = resolution;
            merge.touch_output();
            let remaining = merge.resolutions.iter().filter(|r| r.is_none()).count();
            // Jump to the next open conflict so a keyboard-friendly flow keeps
            // moving forward.
            if resolution.is_some()
                && let Some(next) = merge
                    .resolutions
                    .iter()
                    .enumerate()
                    .skip(conflict + 1)
                    .find(|(_, r)| r.is_none())
                    .map(|(index, _)| index)
            {
                self.files.current_conflict = next;
            }
            self.status = Status::info(format!("{remaining} conflicts left"));
            cx.notify();
        }
    }

    pub fn diff_base_ours(&mut self, cx: &mut Context<Self>) {
        let Some(merge) = self.files.merged.as_ref() else {
            return;
        };
        let base = merge.base_path.clone();
        let ours = merge.ours_path.clone();
        self.open_paths_diff(Some(base), Some(ours), cx);
    }

    pub fn apply_hunk(
        &mut self,
        hunk_index: usize,
        direction: CopyDirection,
        cx: &mut Context<Self>,
    ) {
        let Some(loaded) = self.files.loaded.as_mut() else {
            return;
        };
        match loaded.apply_hunk(hunk_index, direction) {
            Ok(message) => {
                let count = loaded.diff.hunks.len();
                if count > 0 {
                    self.files.current_hunk = self.files.current_hunk.min(count - 1);
                }
                self.status = Status::success(format!("{message} · Ctrl+S to save"));
            }
            Err(error) => {
                self.status = Status::error(error);
            }
        }
        cx.notify();
    }

    pub fn save_diff(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.files.loaded.as_mut() else {
            self.status = Status::info("No diff to save");
            cx.notify();
            return;
        };
        match loaded.save() {
            Ok(paths) if paths.is_empty() => {
                self.status = Status::info("No unsaved changes");
            }
            Ok(paths) => {
                let names: Vec<String> = paths
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect();
                self.status = Status::success(format!("Saved {}", names.join(" and ")));
            }
            Err(error) => {
                self.status = Status::error(error);
            }
        }
        cx.notify();
    }

    pub fn save_merged(&mut self, cx: &mut Context<Self>) {
        let Some(merge) = self.files.merged.as_mut() else {
            self.status = Status::error("Nothing to save");
            cx.notify();
            return;
        };
        let output = merge.output.clone();
        let path = merge.ours_path.clone();
        match std::fs::write(&path, output.as_bytes()) {
            Ok(()) => {
                self.status = Status::success(format!("Saved {}", path.display()));
            }
            Err(error) => {
                self.status = Status::error(format!("Could not save: {error}"));
            }
        }
        cx.notify();
    }

    pub fn compare_folders(&mut self) {
        let left = self.folders.left.trimmed().to_string();
        let right = self.folders.right.trimmed().to_string();
        if left.is_empty() || right.is_empty() {
            self.folders.error = Some("Both folder paths are required".to_string());
            self.folders.comparison = None;
            return;
        }
        let options = cleave_core::filesystem::CompareOptions {
            ignore: self.settings.active_filters(),
            ignore_symlinks: self.settings.folders.ignore_symlinks,
            shallow: self.settings.folders.shallow,
            use_default_ignores: false,
            ..cleave_core::filesystem::CompareOptions::new()
        };
        match cleave_core::filesystem::compare_dirs(Path::new(&left), Path::new(&right), &options) {
            Ok(comparison) => {
                let differences = comparison.stats.differences();
                self.folders.error = None;
                self.folders.comparison = Some(comparison);
                self.status = Status::info(format!("{differences} differences"));
            }
            Err(error) => {
                self.folders.error = Some(error.to_string());
                self.folders.comparison = None;
            }
        }
    }

    pub fn open_repo_from_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.git.path.trimmed().to_string();
        if path.is_empty() {
            return;
        }
        match cleave_core::git::GitRepo::discover(Path::new(&path)) {
            Ok(repo) => {
                self.load_repo(repo.root().to_path_buf());
                window.focus(&self.root_focus);
                cx.notify();
            }
            Err(error) => {
                self.git.error = Some(error.to_string());
                self.git.loaded = None;
                cx.notify();
            }
        }
    }

    pub fn load_repo(&mut self, root: PathBuf) {
        self.git.path.set(root.to_string_lossy().to_string());
        let Ok(repo) = cleave_core::git::GitRepo::discover(&root) else {
            self.git.error = Some(format!("{} is not a git repository", root.display()));
            self.git.loaded = None;
            return;
        };
        let remote = repo.remote_url("origin");
        let slug = remote.as_deref().and_then(RepoSlug::from_remote);
        match repo.status() {
            Ok(status) => {
                let commits = repo.log(40).unwrap_or_default();
                self.git.error = None;
                self.github.repo = slug.clone();
                self.git.loaded = Some(LoadedRepo {
                    root: root.clone(),
                    slug,
                    remote,
                    branch: status.branch,
                    head: status.head.map(|head| head.chars().take(8).collect()),
                    upstream: status.upstream,
                    ahead: status.ahead,
                    behind: status.behind,
                    entries: status.entries,
                    commits,
                });
                self.status = Status::info(format!(
                    "{} · {}",
                    root.display(),
                    self.git
                        .loaded
                        .as_ref()
                        .and_then(|repo| repo.branch.clone())
                        .unwrap_or_else(|| "detached HEAD".to_string())
                ));
            }
            Err(error) => {
                self.git.error = Some(error.to_string());
                self.git.loaded = None;
            }
        }
    }

    pub fn open_git_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(loaded) = self.git.loaded.as_ref() else {
            return;
        };
        let Some(entry) = loaded.entries.get(index) else {
            return;
        };
        if entry.is_conflicted() {
            self.status = Status::error(
                "This file has merge conflicts. Open it in the Files tab to resolve.",
            );
            cx.notify();
            return;
        }
        let root = loaded.root.clone();
        let entry = entry.clone();
        let working = root.join(&entry.path);
        let head_text = if entry.is_untracked() {
            String::new()
        } else {
            cleave_core::git::GitRepo::discover(&root)
                .ok()
                .and_then(|repo| repo.blob_text("HEAD", &entry.path))
                .unwrap_or_default()
        };
        let working_text = if entry.worktree == 'D' || entry.index == 'D' {
            String::new()
        } else {
            cleave_core::text::read_text(&working)
                .map(|file| file.text)
                .unwrap_or_default()
        };
        let left_label = format!("HEAD · {}", entry.path.display());
        let right_label = format!("working tree · {}", entry.path.display());
        match views::files::load_texts(
            &head_text,
            &working_text,
            &left_label,
            &right_label,
            &entry.path,
        ) {
            Ok(mut loaded) => {
                loaded.left_path = Some(entry.path.clone());
                loaded.right_path = Some(entry.path.clone());
                self.files.loaded = Some(loaded);
                self.files.merged = None;
                self.files.error = None;
                self.files.h_offset = 0.0;
                self.files.wrap_scroll.scroll_to_item(0);
                self.files.left.clear();
                self.files.right.clear();
                self.files.path_mode = true;
                self.files.current_hunk = 0;
                self.mode = Mode::Files;
                self.status =
                    Status::info(format!("HEAD ↔ working tree · {}", entry.path.display()));
                cx.notify();
            }
            Err(error) => {
                self.status = Status::error(error);
                cx.notify();
            }
        }
    }

    pub fn open_commit(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(loaded) = self.git.loaded.as_ref() else {
            return;
        };
        let Some(commit) = loaded.commits.get(index).cloned() else {
            return;
        };
        let root = loaded.root.clone();
        let Ok(repo) = cleave_core::git::GitRepo::discover(&root) else {
            return;
        };
        let files = repo.commit_files(&commit.id);
        let Some(file) = files.first().cloned() else {
            self.status = Status::info(format!(
                "{} · {} (merge commit or no file changes)",
                commit.short_id, commit.subject
            ));
            cx.notify();
            return;
        };
        let parent = format!("{}^", commit.id);
        let old_text = repo.blob_text(&parent, &file).unwrap_or_default();
        let new_text = repo.blob_text(&commit.id, &file).unwrap_or_default();
        let left_label = "parent".to_string();
        let right_label = format!("{} · {}", commit.short_id, commit.subject);
        match views::files::load_texts(&old_text, &new_text, &left_label, &right_label, &file) {
            Ok(mut loaded) => {
                loaded.left_path = Some(file.clone());
                loaded.right_path = Some(file.clone());
                self.files.loaded = Some(loaded);
                self.files.merged = None;
                self.files.error = None;
                self.files.current_hunk = 0;
                self.files.h_offset = 0.0;
                self.files.wrap_scroll.scroll_to_item(0);
                self.files.left.clear();
                self.files.right.clear();
                self.files.path_mode = true;
                self.mode = Mode::Files;
                self.status = Status::info(format!(
                    "{} · {} · file 1 of {}",
                    commit.short_id,
                    commit.subject,
                    files.len()
                ));
            }
            Err(error) => {
                self.status = Status::error(error);
            }
        }
        cx.notify();
    }

    pub fn activate_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.status_menu = None;
        if mode == Mode::GitHub {
            if self.github.user.is_none() && !self.github.loading {
                self.connect_github(cx);
            } else if self.github.pulls.is_empty() && !self.github.loading {
                self.refresh_pulls(cx);
            }
        }
        cx.notify();
    }

    pub fn open_github(&mut self, cx: &mut Context<Self>) {
        self.mode = Mode::GitHub;
        if self.github.user.is_none() && !self.github.loading {
            self.connect_github(cx);
        } else if self.github.pulls.is_empty() && !self.github.loading {
            self.refresh_pulls(cx);
        }
        cx.notify();
    }

    pub fn connect_github(&mut self, cx: &mut Context<Self>) {
        self.github.loading = true;
        self.github.error = None;
        self.github.token_error = None;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            cleave_core::github::GitHubClient::connect().map(|(_client, user)| user)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.github.loading = false;
                match result {
                    Ok(user) => {
                        this.github.user = Some(user);
                        this.github.token_error = None;
                        this.status = Status::success("Connected to GitHub");
                        this.refresh_pulls(cx);
                    }
                    Err(error) => {
                        this.github.token_error = Some(error.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn refresh_pulls(&mut self, cx: &mut Context<Self>) {
        let repo = self
            .github
            .repo
            .clone()
            .or_else(|| self.git.loaded.as_ref().and_then(|repo| repo.slug.clone()));
        let Some(repo) = repo else {
            self.github.error =
                Some("Open a repository with a GitHub origin in the Git tab first.".to_string());
            cx.notify();
            return;
        };
        self.github.loading = true;
        self.github.error = None;
        cx.notify();
        let fetch_repo = repo.clone();
        let task = cx.background_executor().spawn(async move {
            let (client, _user) = cleave_core::github::GitHubClient::connect()?;
            let pulls = client.list_pull_requests(&fetch_repo, "open")?;
            Ok::<_, cleave_core::github::GitHubError>(pulls)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.github.loading = false;
                match result {
                    Ok(pulls) => {
                        this.github.repo = Some(repo.clone());
                        this.github.pulls = pulls;
                        this.github.error = None;
                        this.github.last_loaded = Some(SystemTime::now());
                        this.status = Status::success(format!(
                            "{} open pull requests on {}",
                            this.github.pulls.len(),
                            repo
                        ));
                    }
                    Err(error) => {
                        this.github.error = Some(error.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn select_pull_file(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(detail) = self.github.detail.as_mut()
            && index < detail.files.len()
        {
            detail.selected_file = Some(index);
        }
        cx.notify();
    }

    pub fn select_pull(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(pr) = self.github.pulls.get(index).cloned() else {
            return;
        };
        self.github.selected = Some(index);
        self.github.detail = Some(PrDetail {
            pr: pr.clone(),
            files: Vec::new(),
            checks: None,
            selected_file: None,
        });
        self.github.detail_loading = true;
        cx.notify();

        let Some(repo) = self.github.repo.clone() else {
            self.github.detail_loading = false;
            return;
        };
        let number = pr.number;
        let head = pr.head.sha.clone();
        let task = cx.background_executor().spawn(async move {
            let (client, _user) = cleave_core::github::GitHubClient::connect()?;
            let files = client.pull_files(&repo, number)?;
            let checks = client.checks(&repo, &head).ok();
            Ok::<_, cleave_core::github::GitHubError>((files, checks))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.github.detail_loading = false;
                if let Some(detail) = this.github.detail.as_mut() {
                    match result {
                        Ok((files, checks)) => {
                            detail.files = files;
                            detail.checks = checks;
                            if !detail.files.is_empty() {
                                detail.selected_file = Some(0);
                            }
                            this.github.error = None;
                        }
                        Err(error) => {
                            this.github.error = Some(error.to_string());
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for CleaveApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let header = self.render_header(window, cx);
        let body = match self.mode {
            Mode::Files => self.render_files(window, cx),
            Mode::Folders => self.render_folders(window, cx),
            Mode::Git => self.render_git(window, cx),
            Mode::GitHub => self.render_github(window, cx),
        };
        let status = self.render_status_bar(cx);

        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .text_color(theme.text)
            .font_family(FONT_UI)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_global_key(event, window, cx);
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.notify()),
            )
            .child(header)
            .child(div().flex_1().min_h(px(0.)).child(body))
            .child(status);
        if self.prefs_open {
            root = root.child(self.render_preferences(cx));
        }
        if self.shortcuts_open {
            root = root.child(self.render_shortcuts(cx));
        }
        if self.app_menu_open {
            root = root.child(self.render_app_menu(cx));
        }
        if self.about_open {
            root = root.child(self.render_about(cx));
        }
        if self.close_dialog_open {
            root = root.child(self.render_close_dialog(cx));
        }
        if self.status_menu.is_some() {
            root = root.child(self.render_status_menu(cx));
        }
        root
    }
}

impl CleaveApp {
    fn render_header(&self, _window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut tabs = div().flex().items_center().gap_1();
        for mode in Mode::ALL {
            let active = self.mode == mode;
            let mut tab = div()
                .id(SharedString::from(format!("mode-{}", mode.label())))
                .flex()
                .items_center()
                .h(px(30.))
                .px_3()
                .rounded(px(6.))
                .text_size(px(12.5))
                .font_weight(Theme::ui_semibold())
                .cursor_pointer()
                .child(mode.label());
            if active {
                tab = tab
                    .bg(theme.accent_soft)
                    .text_color(theme.accent)
                    .border_1()
                    .border_color(theme.accent.opacity(0.45));
            } else {
                tab = tab
                    .text_color(theme.text_muted)
                    .hover(move |style| style.bg(theme.surface_hover).text_color(theme.text));
            }
            tabs = tabs.child(tab.on_click(cx.listener(move |this, _, window, cx| {
                this.activate_mode(mode, cx);
                window.focus(&this.root_focus);
                cx.notify();
            })));
        }

        let mut right = div().flex().items_center().gap_3();
        if let Some(loaded) = &self.git.loaded {
            let branch = loaded
                .branch
                .clone()
                .unwrap_or_else(|| "detached".to_string());
            right = right.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(badge("git", theme.text_muted, theme.surface_raised))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_muted)
                            .child(branch),
                    ),
            );
        }
        if let Some(user) = &self.github.user {
            right = right.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(badge("gh", theme.success, theme.add_bg))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_muted)
                            .child(user.login.clone()),
                    ),
            );
        }
        right = right.child(
            button(
                "app-menu-button",
                "☰",
                ButtonKind::Ghost,
                theme,
                cx.listener(|this, _, _, cx| {
                    if this.app_menu_open {
                        this.close_app_menu(cx);
                    } else {
                        this.open_app_menu(cx);
                    }
                }),
            )
            .w(px(34.))
            .h(px(28.))
            .px_0(),
        );

        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(56.))
            .px_4()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(px(7.))
                            .bg(theme.accent)
                            .text_color(theme.accent_text)
                            .text_size(px(15.))
                            .font_weight(Theme::ui_bold())
                            .child("C"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(Theme::ui_bold())
                                    .text_color(theme.text)
                                    .child("CLEAVE"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .child("visual diff & merge"),
                            ),
                    )
                    .child(div().w(px(18.)).h(px(1.)))
                    .child(tabs),
            )
            .child(right)
    }

    fn render_status_bar(&self, _cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let color = match self.status.kind {
            StatusKind::Info => theme.text_muted,
            StatusKind::Success => theme.success,
            StatusKind::Error => theme.danger,
        };
        let hint = if self
            .files
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.editable)
        {
            "→ / ← copy a change · Ctrl+S saves · F7 walks changes"
        } else if self.files.loaded.is_some() {
            "F7 / Shift+F7 to walk changes"
        } else {
            "Tip: pass two paths on the command line, or use Browse"
        };

        let mut right = div().flex().items_center().gap_2();
        right = right.child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_faint)
                .child(hint),
        );
        if self.files.loaded.is_none() {
            right = right.child(
                div()
                    .text_size(px(10.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.text_faint)
                    .child(format!("v{} · GPL-3.0", cleave_core::VERSION)),
            );
        }

        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .px_3()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(6.)).rounded_full().bg(color))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(color)
                            .child(self.status.text.clone()),
                    ),
            )
            .child(right)
    }

    pub fn toggle_status_menu(
        &mut self,
        menu: StatusMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_menu = if self.status_menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
        if self.status_menu == Some(StatusMenu::Goto) {
            window.focus(&self.goto_line.focus);
        }
        cx.notify();
    }

    fn handle_global_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let secondary = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let alt = event.keystroke.modifiers.alt;

        if self.close_dialog_open {
            if key == "escape" {
                self.cancel_close(cx);
            }
            return;
        }
        if self.about_open || self.app_menu_open {
            if key == "escape" {
                self.about_open = false;
                self.app_menu_open = false;
                cx.notify();
            }
            return;
        }
        if self.find_open && key == "escape" {
            self.find_open = false;
            cx.notify();
            return;
        }
        if self.prefs_open || self.shortcuts_open {
            if key == "escape" {
                self.prefs_open = false;
                self.shortcuts_open = false;
                cx.notify();
            }
            return;
        }
        if key == "escape" {
            if self.status_menu.take().is_some() {
                cx.notify();
            } else {
                window.blur();
            }
            return;
        }
        if key == "f1" {
            self.open_shortcuts(cx);
            return;
        }
        if key == "f5" {
            self.refresh_comparison(cx);
            return;
        }
        if secondary && key == "," {
            self.open_preferences(cx);
            return;
        }
        if secondary && key.eq_ignore_ascii_case("o") {
            if event.keystroke.modifiers.shift {
                self.pick_file(Field::FileRight, cx);
            } else {
                self.pick_file(Field::FileLeft, cx);
            }
            return;
        }
        if secondary && key.eq_ignore_ascii_case("w") {
            if self
                .files
                .loaded
                .as_ref()
                .is_some_and(|loaded| loaded.dirty())
            {
                self.status = Status::error("Save or clear the comparison before closing");
                cx.notify();
            } else {
                self.clear_files(cx);
            }
            return;
        }
        if secondary && key.eq_ignore_ascii_case("q") {
            self.request_quit(window, cx);
            return;
        }
        if secondary && key.eq_ignore_ascii_case("f") {
            self.open_find(window, cx);
            return;
        }
        if secondary && key.eq_ignore_ascii_case("g") {
            if self.github.user.is_some() {
                self.refresh_pulls(cx);
            } else {
                self.open_github(cx);
            }
            return;
        }
        if secondary && matches!(key, "1" | "2" | "3" | "4") {
            let mode = match key {
                "1" => Mode::Files,
                "2" => Mode::Folders,
                "3" => Mode::Git,
                "4" => Mode::GitHub,
                _ => self.mode,
            };
            self.activate_mode(mode, cx);
            return;
        }
        if secondary && key == "tab" {
            let current = Mode::ALL
                .iter()
                .position(|mode| *mode == self.mode)
                .unwrap_or(0);
            let next = if event.keystroke.modifiers.shift {
                (current + Mode::ALL.len() - 1) % Mode::ALL.len()
            } else {
                (current + 1) % Mode::ALL.len()
            };
            self.activate_mode(Mode::ALL[next], cx);
            return;
        }
        if alt && key == "up" {
            self.previous_hunk();
            cx.notify();
            return;
        }
        if alt && key == "down" {
            self.next_hunk();
            cx.notify();
            return;
        }
        if alt && key == "right" {
            let index = self.files.current_hunk;
            self.apply_hunk(index, CopyDirection::LeftToRight, cx);
            return;
        }
        if alt && key == "left" {
            let index = self.files.current_hunk;
            self.apply_hunk(index, CopyDirection::RightToLeft, cx);
            return;
        }

        if secondary && key.eq_ignore_ascii_case("s") {
            self.save_diff(cx);
            return;
        }
        match key {
            "f7" => {
                if event.keystroke.modifiers.shift {
                    self.previous_hunk();
                } else {
                    self.next_hunk();
                }
                cx.notify();
            }
            "f1" => {
                self.mode = Mode::Files;
                window.focus(&self.files.left.focus);
                cx.notify();
            }
            "f2" => {
                self.mode = Mode::Folders;
                cx.notify();
            }
            "f3" => {
                self.mode = Mode::Git;
                cx.notify();
            }
            "f4" => {
                self.open_github(cx);
            }
            _ => {}
        }
    }

    pub fn next_hunk(&mut self) {
        let Some(loaded) = &self.files.loaded else {
            return;
        };
        if loaded.diff.hunks.is_empty() {
            return;
        }
        self.files.current_hunk = (self.files.current_hunk + 1) % loaded.diff.hunks.len();
        let hunk = &loaded.diff.hunks[self.files.current_hunk];
        let row = hunk.row_start;
        self.current_line = if hunk.left_len > 0 {
            hunk.left_start + 1
        } else {
            hunk.right_start + 1
        };
        if self.settings.editor.wrap_lines {
            self.files.wrap_scroll.scroll_to_item(row);
        } else {
            self.files
                .scroll
                .scroll_to_item(row, gpui::ScrollStrategy::Top);
        }
    }

    pub fn previous_hunk(&mut self) {
        let Some(loaded) = &self.files.loaded else {
            return;
        };
        if loaded.diff.hunks.is_empty() {
            return;
        }
        let count = loaded.diff.hunks.len();
        self.files.current_hunk = (self.files.current_hunk + count - 1) % count;
        let hunk = &loaded.diff.hunks[self.files.current_hunk];
        let row = hunk.row_start;
        self.current_line = if hunk.left_len > 0 {
            hunk.left_start + 1
        } else {
            hunk.right_start + 1
        };
        if self.settings.editor.wrap_lines {
            self.files.wrap_scroll.scroll_to_item(row);
        } else {
            self.files
                .scroll
                .scroll_to_item(row, gpui::ScrollStrategy::Top);
        }
    }

    pub fn open_paths_diff(
        &mut self,
        left: Option<PathBuf>,
        right: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        match views::files::load_diff_with_mode(
            left.as_deref(),
            right.as_deref(),
            self.settings.compare.whitespace.to_mode(),
        ) {
            Ok(loaded) => {
                let changed = loaded.diff.stats.changed();
                self.files.left.set(
                    left.map(|path| path.to_string_lossy().to_string())
                        .unwrap_or_default(),
                );
                self.files.right.set(
                    right
                        .map(|path| path.to_string_lossy().to_string())
                        .unwrap_or_default(),
                );
                self.files.loaded = Some(loaded);
                self.files.merged = None;
                self.files.error = None;
                self.files.merge = false;
                self.files.h_offset = 0.0;
                self.files.wrap_scroll.scroll_to_item(0);
                self.files.current_hunk = 0;
                self.mode = Mode::Files;
                self.status = Status::info(if changed == 0 {
                    "Files are identical".to_string()
                } else {
                    format!("{changed} changed lines")
                });
            }
            Err(error) => {
                self.status = Status::error(error);
            }
        }
        cx.notify();
    }

    pub fn reload_repo(&mut self, cx: &mut Context<Self>) {
        let path = self
            .git
            .loaded
            .as_ref()
            .map(|repo| repo.root.clone())
            .unwrap_or_else(|| PathBuf::from(self.git.path.trimmed()));
        if path.as_os_str().is_empty() {
            return;
        }
        self.load_repo(path);
        cx.notify();
    }

    pub fn pick_file(&mut self, field: Field, cx: &mut Context<Self>) {
        let start = {
            let current = self.input(field).trimmed().to_string();
            let path = PathBuf::from(current);
            path.parent().map(|parent| parent.to_path_buf())
        };
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = start.filter(|dir| dir.exists()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.input_mut(field)
                .set(path.to_string_lossy().to_string());
            self.set_status(Status::info(format!("Selected {}", path.display())), cx);
        }
        cx.notify();
    }

    pub fn pick_folder(&mut self, field: Field, cx: &mut Context<Self>) {
        let start = {
            let current = self.input(field).trimmed().to_string();
            let path = PathBuf::from(current);
            path.parent().map(|parent| parent.to_path_buf())
        };
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = start.filter(|dir| dir.exists()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_folder() {
            self.input_mut(field)
                .set(path.to_string_lossy().to_string());
            self.set_status(Status::info(format!("Selected {}", path.display())), cx);
        }
        cx.notify();
    }

    pub fn focus_field(&self, field: Field, window: &mut Window) {
        let handle = self.input(field).focus.clone();
        window.focus(&handle);
    }
}

pub(crate) fn status_button<F>(
    id: &'static str,
    label: impl Into<SharedString>,
    theme: Theme,
    active: bool,
    on_click: F,
) -> gpui::Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    let mut button = div()
        .id(id)
        .flex()
        .items_center()
        .h(px(22.))
        .px_2()
        .rounded(px(4.))
        .text_size(px(10.5))
        .font_family(FONT_CODE)
        .cursor_pointer()
        .child(label.into());
    button = if active {
        button
            .bg(theme.accent_soft)
            .text_color(theme.accent)
            .border_1()
            .border_color(theme.accent.opacity(0.5))
    } else {
        button
            .text_color(theme.text_muted)
            .hover(move |style| style.bg(theme.surface_hover).text_color(theme.text))
    };
    button.on_click(on_click)
}
