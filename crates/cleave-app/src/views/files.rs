// SPDX-License-Identifier: GPL-3.0-or-later

//! The Files tab: two-way diff and three-way merge.

use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui::{
    Div, MouseButton, SharedString, StyledText, TextRun, UniformListScrollHandle, Window, div,
    prelude::*, px, uniform_list,
};

use cleave_core::diff::{CopyDirection, FileDiff, RowKind, WhitespaceMode};
use cleave_core::merge::{MergeResult, Resolution, Segment};
use cleave_core::syntax::{Language, TokenKind, TokenSpan, highlight_lines};
use cleave_core::text::{TextFile, read_text};

use crate::app::{CleaveApp, Field, Mode};
use crate::settings::EditorSettings;
use crate::theme::{FONT_CODE, FONT_UI, Theme};
use crate::ui::{ButtonKind, badge, button, key_hint, text_field};

#[derive(Clone, Copy)]
struct PaneDrag;

struct PaneDragPreview;

impl gpui::Render for PaneDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(1.))
    }
}

#[derive(Clone, Copy, Debug)]
struct DisplayPrefs {
    row_height: f32,
    font_size: f32,
    show_line_numbers: bool,
    show_whitespace: bool,
    syntax_highlighting: bool,
    wrap_lines: bool,
    tab_width: usize,
}

impl DisplayPrefs {
    fn from(settings: &EditorSettings) -> Self {
        Self {
            row_height: settings.row_height(),
            font_size: settings.font_size(),
            show_line_numbers: settings.show_line_numbers,
            show_whitespace: settings.show_whitespace,
            syntax_highlighting: settings.syntax_highlighting,
            wrap_lines: settings.wrap_lines,
            tab_width: settings.tab_width(),
        }
    }
}

fn pane_code_width(display: &DisplayPrefs, viewport: f32, grow: f32) -> f32 {
    let pane = ((viewport - 24.0 - 46.0) * grow).max(40.0);
    let gutter = if display.show_line_numbers {
        48.0
    } else {
        10.0
    };
    (pane - gutter - 18.0 - 8.0).max(20.0)
}

fn max_h_offset(loaded: &LoadedDiff, display: &DisplayPrefs, viewport: f32, ratio: f32) -> f32 {
    let max_chars = loaded
        .diff
        .left_lines
        .iter()
        .chain(loaded.diff.right_lines.iter())
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let content = max_chars as f32 * display.font_size * 0.62 + 8.0;
    let narrow = ratio.min(1.0 - ratio);
    (content - pane_code_width(display, viewport, narrow)).max(0.0)
}

pub struct LoadedDiff {
    pub left_label: String,
    pub right_label: String,
    pub left_path: Option<PathBuf>,
    pub right_path: Option<PathBuf>,
    pub diff: FileDiff,
    pub left_spans: Vec<Vec<TokenSpan>>,
    pub right_spans: Vec<Vec<TokenSpan>>,
    pub left_info: Option<TextFile>,
    pub right_info: Option<TextFile>,
    pub language: Language,
    pub binary: Option<(u64, u64)>,
    pub left_missing: bool,
    pub right_missing: bool,
    /// Both sides are real files that can be written.
    pub editable: bool,
    pub left_dirty: bool,
    pub right_dirty: bool,
    pub whitespace_mode: WhitespaceMode,
}

impl LoadedDiff {
    pub fn left_name(&self) -> String {
        self.left_path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.left_label.clone())
    }

    pub fn right_name(&self) -> String {
        self.right_path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.right_label.clone())
    }

    pub fn is_binary(&self) -> bool {
        self.binary.is_some()
    }

    pub fn dirty(&self) -> bool {
        self.left_dirty || self.right_dirty
    }

    fn line_ending(info: Option<&TextFile>) -> &'static str {
        match info.map(|file| file.line_ending) {
            Some(cleave_core::text::LineEnding::Crlf) => "\r\n",
            Some(cleave_core::text::LineEnding::Cr) => "\r",
            _ => "\n",
        }
    }

    pub fn left_text(&self) -> String {
        render_text(
            &self.diff.left_lines,
            self.diff.left_ends_with_newline,
            Self::line_ending(self.left_info.as_ref()),
        )
    }

    pub fn right_text(&self) -> String {
        render_text(
            &self.diff.right_lines,
            self.diff.right_ends_with_newline,
            Self::line_ending(self.right_info.as_ref()),
        )
    }

    /// Copy one change block in the requested direction and rebuild the diff.
    pub fn apply_hunk(
        &mut self,
        hunk_index: usize,
        direction: CopyDirection,
    ) -> Result<String, String> {
        if !self.editable {
            return Err("This diff is read-only".to_string());
        }
        let hunk = self
            .diff
            .hunks
            .get(hunk_index)
            .cloned()
            .ok_or_else(|| "This change is no longer available".to_string())?;
        let (left_lines, right_lines) = cleave_core::diff::copy_hunk(
            &self.diff.left_lines,
            &self.diff.right_lines,
            &hunk,
            direction,
        );
        let left_text = render_text(
            &left_lines,
            self.diff.left_ends_with_newline,
            Self::line_ending(self.left_info.as_ref()),
        );
        let right_text = render_text(
            &right_lines,
            self.diff.right_ends_with_newline,
            Self::line_ending(self.right_info.as_ref()),
        );
        let path_hint = self
            .left_path
            .as_deref()
            .or(self.right_path.as_deref())
            .unwrap_or(Path::new("file.txt"))
            .to_path_buf();
        let labels = (self.left_label.clone(), self.right_label.clone());
        let mut rebuilt = load_texts_with_mode(
            &left_text,
            &right_text,
            &labels.0,
            &labels.1,
            &path_hint,
            self.whitespace_mode,
        )?;
        rebuilt.left_path = self.left_path.clone();
        rebuilt.right_path = self.right_path.clone();
        rebuilt.left_info = self.left_info.clone();
        rebuilt.right_info = self.right_info.clone();
        rebuilt.left_missing = self.left_missing;
        rebuilt.right_missing = self.right_missing;
        rebuilt.editable = true;
        rebuilt.whitespace_mode = self.whitespace_mode;
        rebuilt.language = self.language;
        rebuilt.rebuild_highlighting();
        rebuilt.left_dirty = self.left_dirty || direction == CopyDirection::RightToLeft;
        rebuilt.right_dirty = self.right_dirty || direction == CopyDirection::LeftToRight;
        *self = rebuilt;
        Ok(match direction {
            CopyDirection::LeftToRight => "Copied change A → B".to_string(),
            CopyDirection::RightToLeft => "Copied change B → A".to_string(),
        })
    }

    pub fn rebuild_highlighting(&mut self) {
        if self.language == Language::Unknown {
            self.left_spans.clear();
            self.right_spans.clear();
            return;
        }
        self.left_spans =
            cleave_core::syntax::highlight_lines_for(self.language, &self.diff.left_lines);
        self.right_spans =
            cleave_core::syntax::highlight_lines_for(self.language, &self.diff.right_lines);
    }

    /// Write one side to a new path using its current encoding and line endings.
    pub fn save_side_as(&self, path: &Path, left: bool) -> Result<(), String> {
        let (text, encoding) = if left {
            (
                self.left_text(),
                self.left_info
                    .as_ref()
                    .map(|file| file.encoding)
                    .unwrap_or(cleave_core::text::Encoding::Utf8),
            )
        } else {
            (
                self.right_text(),
                self.right_info
                    .as_ref()
                    .map(|file| file.encoding)
                    .unwrap_or(cleave_core::text::Encoding::Utf8),
            )
        };
        let bytes = cleave_core::text::encode(&text, encoding);
        std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Write the edited sides back to disk. Returns the paths that were saved.
    pub fn save(&mut self) -> Result<Vec<PathBuf>, String> {
        if !self.editable {
            return Err("This diff is read-only".to_string());
        }
        let mut saved = Vec::new();
        if self.left_dirty {
            let path = self
                .left_path
                .clone()
                .ok_or_else(|| "No left file to save".to_string())?;
            let encoding = self
                .left_info
                .as_ref()
                .map(|file| file.encoding)
                .unwrap_or(cleave_core::text::Encoding::Utf8);
            let bytes = cleave_core::text::encode(&self.left_text(), encoding);
            std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
            self.left_dirty = false;
            saved.push(path);
        }
        if self.right_dirty {
            let path = self
                .right_path
                .clone()
                .ok_or_else(|| "No right file to save".to_string())?;
            let encoding = self
                .right_info
                .as_ref()
                .map(|file| file.encoding)
                .unwrap_or(cleave_core::text::Encoding::Utf8);
            let bytes = cleave_core::text::encode(&self.right_text(), encoding);
            std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
            self.right_dirty = false;
            saved.push(path);
        }
        Ok(saved)
    }
}

pub struct LoadedMerge {
    pub base_path: PathBuf,
    pub ours_path: PathBuf,
    pub result: MergeResult,
    pub resolutions: Vec<Option<Resolution>>,
    pub output: String,
}

impl LoadedMerge {
    pub fn touch_output(&mut self) {
        self.output = self.result.render(&self.resolutions);
    }

    pub fn unresolved(&self) -> usize {
        self.resolutions.iter().filter(|r| r.is_none()).count()
    }
}

fn read_side(path: Option<&Path>) -> Result<Option<TextFile>, String> {
    let Some(path) = path else {
        return Ok(None);
    };
    match read_text(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn render_text(lines: &[String], ends_with_newline: bool, ending: &str) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut text = lines.join(ending);
    if ends_with_newline {
        text.push_str(ending);
    }
    text
}

/// Load a two-way diff from disk. Missing files are treated as empty.
pub fn load_diff_with_mode(
    left: Option<&Path>,
    right: Option<&Path>,
    whitespace: WhitespaceMode,
) -> Result<LoadedDiff, String> {
    let left_info = read_side(left)?;
    let right_info = read_side(right)?;
    let left_label = left
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "empty".to_string());
    let right_label = right
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "empty".to_string());
    let language_path = left.or(right).unwrap_or(Path::new("file.txt"));
    let binary = match (&left_info, &right_info) {
        (Some(left_file), _) if left_file.binary => Some((
            left_file.byte_len,
            right_info.as_ref().map_or(0, |f| f.byte_len),
        )),
        (_, Some(right_file)) if right_file.binary => Some((
            left_info.as_ref().map_or(0, |f| f.byte_len),
            right_file.byte_len,
        )),
        _ => None,
    };
    if let Some(sizes) = binary {
        return Ok(LoadedDiff {
            left_label: left_label.clone(),
            right_label: right_label.clone(),
            left_path: left.map(Path::to_path_buf),
            right_path: right.map(Path::to_path_buf),
            diff: FileDiff::default(),
            left_spans: Vec::new(),
            right_spans: Vec::new(),
            left_info,
            right_info,
            language: Language::Unknown,
            binary: Some(sizes),
            left_missing: left.is_some_and(|path| !path.exists()),
            right_missing: right.is_some_and(|path| !path.exists()),
            editable: false,
            left_dirty: false,
            right_dirty: false,
            whitespace_mode: WhitespaceMode::Exact,
        });
    }
    let left_text = left_info
        .as_ref()
        .map(|file| file.text.clone())
        .unwrap_or_default();
    let right_text = right_info
        .as_ref()
        .map(|file| file.text.clone())
        .unwrap_or_default();
    let mut loaded = load_texts_with_mode(
        &left_text,
        &right_text,
        &left_label,
        &right_label,
        language_path,
        whitespace,
    )?;
    loaded.left_path = left.map(Path::to_path_buf);
    loaded.right_path = right.map(Path::to_path_buf);
    loaded.left_info = left_info;
    loaded.right_info = right_info;
    loaded.left_missing = left.is_some_and(|path| !path.exists());
    loaded.right_missing = right.is_some_and(|path| !path.exists());
    loaded.editable =
        left.is_some_and(|path| path.exists()) && right.is_some_and(|path| path.exists());
    Ok(loaded)
}

/// Build a diff from already loaded text, with a path hint for highlighting.
pub fn load_texts(
    left_text: &str,
    right_text: &str,
    left_label: &str,
    right_label: &str,
    path_hint: &Path,
) -> Result<LoadedDiff, String> {
    load_texts_with_mode(
        left_text,
        right_text,
        left_label,
        right_label,
        path_hint,
        WhitespaceMode::Exact,
    )
}

pub fn load_texts_with_mode(
    left_text: &str,
    right_text: &str,
    left_label: &str,
    right_label: &str,
    path_hint: &Path,
    whitespace: WhitespaceMode,
) -> Result<LoadedDiff, String> {
    let diff = FileDiff::new_with_whitespace(left_text, right_text, whitespace);
    let language = Language::from_path(path_hint);
    let left_spans = if language == Language::Unknown {
        Vec::new()
    } else {
        highlight_lines(path_hint, &diff.left_lines)
    };
    let right_language = Language::from_path(path_hint);
    let right_spans = if right_language == Language::Unknown {
        Vec::new()
    } else {
        highlight_lines(path_hint, &diff.right_lines)
    };
    Ok(LoadedDiff {
        left_label: left_label.to_string(),
        right_label: right_label.to_string(),
        left_path: None,
        right_path: None,
        diff,
        left_spans,
        right_spans,
        left_info: None,
        right_info: None,
        language,
        binary: None,
        left_missing: false,
        right_missing: false,
        editable: false,
        left_dirty: false,
        right_dirty: false,
        whitespace_mode: whitespace,
    })
}

pub fn load_merge(base: &str, ours: &str, theirs: &str) -> Result<LoadedMerge, String> {
    let base_path = PathBuf::from(base);
    let ours_path = PathBuf::from(ours);
    let theirs_path = PathBuf::from(theirs);
    let read = |path: &Path| -> Result<TextFile, String> {
        let file = read_text(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if file.binary {
            return Err(format!("{} is a binary file", path.display()));
        }
        Ok(file)
    };
    let base_file = read(&base_path)?;
    let ours_file = read(&ours_path)?;
    let theirs_file = read(&theirs_path)?;
    let (base_lines, _) = cleave_core::diff::split_lines(&base_file.text);
    let (ours_lines, _) = cleave_core::diff::split_lines(&ours_file.text);
    let (theirs_lines, _) = cleave_core::diff::split_lines(&theirs_file.text);
    let result = cleave_core::merge::merge3(&base_lines, &ours_lines, &theirs_lines);
    let resolutions = vec![None; result.conflict_count()];
    let mut merge = LoadedMerge {
        base_path,
        ours_path,
        result,
        resolutions,
        output: String::new(),
    };
    merge.touch_output();
    Ok(merge)
}

impl CleaveApp {
    pub fn render_files(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut root = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .child(self.files_toolbar(window, cx));
        if self.files.merge {
            root = root.child(self.merge_body(window, cx));
        } else if let Some(loaded) = &self.files.loaded {
            root = root
                .child(self.render_file_controls(cx))
                .child(self.find_bar_if_open(cx))
                .child(self.diff_view(loaded, window, cx))
                .child(self.horizontal_scroll(loaded, window, cx));
        } else {
            root = root.child(self.files_empty_state(window, cx));
        }
        root
    }

    fn find_bar_if_open(&self, cx: &mut Context<Self>) -> Div {
        if self.find_open {
            div().child(self.find_bar(cx))
        } else {
            div()
        }
    }

    fn find_bar(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let state = &self.find_query;
        let count = if self.find_matches.is_empty() {
            "0/0".to_string()
        } else {
            format!(
                "{}/{}",
                self.find_index.min(self.find_matches.len() - 1) + 1,
                self.find_matches.len()
            )
        };
        div()
            .id("find-bar")
            .flex()
            .items_center()
            .gap_2()
            .h(px(34.))
            .px_3()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.surface_raised)
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(Theme::ui_bold())
                    .text_color(theme.text_faint)
                    .child("FIND"),
            )
            .child(
                text_field(
                    state,
                    theme,
                    "find-field",
                    None,
                    true,
                    Some(SharedString::from("Search this diff")),
                )
                .w(px(320.))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.focus_field(Field::Find, window);
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(|this, event, window, cx| {
                    this.handle_field_key(Field::Find, event, window, cx);
                })),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.text_muted)
                    .child(count),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        button(
                            "find-prev",
                            "‹",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.find_previous();
                                cx.notify();
                            }),
                        )
                        .w(px(24.))
                        .h(px(22.))
                        .px_0(),
                    )
                    .child(
                        button(
                            "find-next",
                            "›",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.find_next();
                                cx.notify();
                            }),
                        )
                        .w(px(24.))
                        .h(px(22.))
                        .px_0(),
                    ),
            )
            .child(
                button(
                    "find-close",
                    "×",
                    ButtonKind::Ghost,
                    theme,
                    cx.listener(|this, _, _, cx| this.close_find(cx)),
                )
                .w(px(24.))
                .h(px(22.))
                .px_0(),
            )
    }

    fn horizontal_scroll(
        &self,
        loaded: &LoadedDiff,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let display = DisplayPrefs::from(&self.settings.editor);
        if display.wrap_lines {
            return div();
        }
        let viewport = (f32::from(window.viewport_size().width) - 16.0).max(200.0);
        let ratio = self.files.pane_ratio.clamp(0.22, 0.78);
        let max_offset = max_h_offset(loaded, &display, viewport, ratio);
        if max_offset <= 0.5 {
            return div();
        }
        let offset = self.files.h_offset.clamp(0.0, max_offset);
        let track_width = (viewport - 96.0).max(120.0);
        let code_width = pane_code_width(&display, viewport, ratio.min(1.0 - ratio));
        let thumb_width =
            (code_width / (code_width + max_offset) * track_width).clamp(30.0, track_width);
        let thumb_left = (offset / max_offset) * (track_width - thumb_width);
        let page = (code_width * 0.8).max(80.0);

        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(16.))
            .px_2()
            .border_t_1()
            .border_color(theme.border.opacity(0.5))
            .bg(theme.surface)
            .child(
                button(
                    "h-scroll-left",
                    "‹",
                    ButtonKind::Ghost,
                    theme,
                    cx.listener(move |this, _, _, cx| {
                        this.files.h_offset = (this.files.h_offset - page).max(0.0);
                        cx.notify();
                    }),
                )
                .w(px(20.))
                .h(px(16.))
                .px_0(),
            )
            .child(
                div()
                    .id("h-scroll-track")
                    .relative()
                    .flex_1()
                    .h(px(8.))
                    .rounded(px(4.))
                    .bg(theme.surface_raised)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            let center = f32::from(window.viewport_size().width) / 2.0;
                            let direction = if f32::from(event.position.x) >= center {
                                1.0
                            } else {
                                -1.0
                            };
                            this.files.h_offset =
                                (this.files.h_offset + direction * page).clamp(0.0, max_offset);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(0.))
                            .left(px(thumb_left))
                            .w(px(thumb_width))
                            .h(px(8.))
                            .rounded(px(4.))
                            .bg(theme.accent.opacity(0.8)),
                    ),
            )
            .child(
                button(
                    "h-scroll-right",
                    "›",
                    ButtonKind::Ghost,
                    theme,
                    cx.listener(move |this, _, _, cx| {
                        this.files.h_offset = (this.files.h_offset + page).clamp(0.0, max_offset);
                        cx.notify();
                    }),
                )
                .w(px(20.))
                .h(px(16.))
                .px_0(),
            )
    }

    fn render_file_controls(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let Some(loaded) = self.files.loaded.as_ref() else {
            return div().id("file-controls-empty");
        };
        let encoding = loaded
            .left_info
            .as_ref()
            .map(|info| info.encoding.label())
            .unwrap_or("UTF-8");
        let lines = loaded
            .diff
            .left_lines
            .len()
            .max(loaded.diff.right_lines.len());
        let wrap_paused = self.settings.editor.wrap_lines && loaded.diff.rows.len() > 4000;
        let summary = if wrap_paused {
            format!("{} · {lines} lines · wrap paused", loaded.language.label())
        } else {
            format!("{} · {lines} lines", loaded.language.label())
        };
        let stats = loaded.diff.stats;
        let hunk_count = loaded.diff.hunks.len();
        let current = if hunk_count == 0 {
            0
        } else {
            self.files.current_hunk.min(hunk_count - 1) + 1
        };
        let side_info = |tag: &str, info: Option<&TextFile>, missing: bool| {
            let text = if missing {
                format!("{tag} missing")
            } else if let Some(info) = info {
                format!(
                    "{tag} {} {}",
                    info.encoding.label(),
                    cleave_core::text::format_bytes(info.byte_len)
                )
            } else {
                tag.to_string()
            };
            div()
                .text_size(px(10.5))
                .font_family(FONT_CODE)
                .text_color(theme.text_faint)
                .child(text)
        };
        div()
            .id("file-controls")
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .h(px(28.))
            .px_3()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(side_info(
                        "A",
                        loaded.left_info.as_ref(),
                        loaded.left_missing,
                    ))
                    .child(side_info(
                        "B",
                        loaded.right_info.as_ref(),
                        loaded.right_missing,
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_faint)
                            .child(summary),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(stats.is_empty(), |this| {
                        this.child(badge("identical", theme.success, theme.add_bg))
                    })
                    .when(!stats.is_empty(), |this| {
                        this.child(badge(
                            format!("+{}", stats.added),
                            theme.success,
                            theme.add_bg,
                        ))
                        .child(badge(
                            format!("−{}", stats.removed),
                            theme.danger,
                            theme.delete_bg,
                        ))
                        .child(badge(
                            format!("~{}", stats.modified),
                            theme.warning,
                            theme.modify_bg,
                        ))
                    })
                    .when(loaded.editable && loaded.dirty(), |this| {
                        this.child(badge("unsaved", theme.warning, theme.modify_bg))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        button(
                            "file-prev-hunk",
                            "‹",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.previous_hunk();
                                cx.notify();
                            }),
                        )
                        .w(px(22.))
                        .h(px(20.))
                        .px_0(),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_muted)
                            .child(format!("{current}/{hunk_count}")),
                    )
                    .child(
                        button(
                            "file-next-hunk",
                            "›",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.next_hunk();
                                cx.notify();
                            }),
                        )
                        .w(px(22.))
                        .h(px(20.))
                        .px_0(),
                    ),
            )
            .child(crate::app::status_button(
                "file-display",
                "Display",
                theme,
                self.status_menu == Some(crate::app::StatusMenu::Display),
                cx.listener(|this, _, window, cx| {
                    this.toggle_status_menu(crate::app::StatusMenu::Display, window, cx)
                }),
            ))
            .child(crate::app::status_button(
                "file-encoding",
                encoding,
                theme,
                self.status_menu == Some(crate::app::StatusMenu::Encoding),
                cx.listener(|this, _, window, cx| {
                    this.toggle_status_menu(crate::app::StatusMenu::Encoding, window, cx)
                }),
            ))
            .child(crate::app::status_button(
                "file-syntax",
                loaded.language.label(),
                theme,
                self.status_menu == Some(crate::app::StatusMenu::Syntax),
                cx.listener(|this, _, window, cx| {
                    this.toggle_status_menu(crate::app::StatusMenu::Syntax, window, cx)
                }),
            ))
            .child(crate::app::status_button(
                "file-goto",
                format!("Ln {}", self.current_line),
                theme,
                self.status_menu == Some(crate::app::StatusMenu::Goto),
                cx.listener(|this, _, window, cx| {
                    this.toggle_status_menu(crate::app::StatusMenu::Goto, window, cx)
                }),
            ))
    }

    fn files_toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let merge = self.files.merge;

        let segmented = {
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(1.))
                .p(px(2.))
                .rounded(px(7.))
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border);
            for (value, label) in [(false, "2-way"), (true, "3-way")] {
                let active = merge == value;
                let mut tab = div()
                    .id(if value { "merge-tab" } else { "diff-tab" })
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .px_2p5()
                    .rounded(px(5.))
                    .text_size(px(11.5))
                    .font_family(FONT_UI)
                    .font_weight(Theme::ui_semibold())
                    .cursor_pointer()
                    .child(label);
                tab = if active {
                    tab.bg(theme.accent_soft).text_color(theme.accent)
                } else {
                    tab.text_color(theme.text_muted)
                        .hover(move |style| style.text_color(theme.text))
                };
                row = row.child(tab.on_click(cx.listener(move |this, _, window, cx| {
                    this.files.merge = value;
                    this.files.error = None;
                    if value {
                        window.focus(&this.files.base.focus);
                    } else {
                        window.focus(&this.files.left.focus);
                    }
                    cx.notify();
                })));
            }
            row
        };

        let mut fields = div().flex().items_center().gap_2().flex_1().min_w(px(0.));
        if merge {
            fields = fields
                .child(self.field_input(Field::FileBase, "BASE", window, cx))
                .child(
                    button(
                        "pick-base-field",
                        "…",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, _, cx| this.pick_file(Field::FileBase, cx)),
                    )
                    .w(px(30.))
                    .px_0(),
                )
                .child(self.field_input(Field::FileLeft, "OURS", window, cx))
                .child(
                    button(
                        "pick-ours-field",
                        "…",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, _, cx| this.pick_file(Field::FileLeft, cx)),
                    )
                    .w(px(30.))
                    .px_0(),
                )
                .child(self.field_input(Field::FileRight, "THEIRS", window, cx))
                .child(
                    button(
                        "pick-theirs-field",
                        "…",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, _, cx| this.pick_file(Field::FileRight, cx)),
                    )
                    .w(px(30.))
                    .px_0(),
                );
        } else {
            fields = fields
                .child(self.field_input(Field::FileLeft, "A", window, cx))
                .child(
                    button(
                        "pick-left-field",
                        "…",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, _, cx| this.pick_file(Field::FileLeft, cx)),
                    )
                    .w(px(30.))
                    .px_0(),
                )
                .child(
                    button(
                        "swap-files",
                        "⇄",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(|this, _, _, cx| this.swap_files(cx)),
                    )
                    .w(px(34.))
                    .px_0(),
                )
                .child(self.field_input(Field::FileRight, "B", window, cx))
                .child(
                    button(
                        "pick-right-field",
                        "…",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, _, cx| this.pick_file(Field::FileRight, cx)),
                    )
                    .w(px(30.))
                    .px_0(),
                );
        }

        let mut actions = div().flex().items_center().gap_2();
        if self.files.path_mode {
            actions = actions.child(badge("Git snapshot", theme.info, theme.selection));
        }
        if merge {
            actions = actions.child(
                button(
                    "merge-files",
                    "Merge",
                    ButtonKind::Primary,
                    theme,
                    cx.listener(|this, _, _, cx| {
                        this.merge_files();
                        cx.notify();
                    }),
                )
                .px_4(),
            );
        } else {
            actions = actions
                .child(
                    button(
                        "compare-files",
                        "Compare",
                        ButtonKind::Primary,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.compare_files();
                            cx.notify();
                        }),
                    )
                    .px_4(),
                )
                .child(
                    button(
                        "clear-files",
                        "Clear",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(|this, _, _, cx| this.clear_files(cx)),
                    )
                    .px_3(),
                );
        }
        if !merge
            && self
                .files
                .loaded
                .as_ref()
                .is_some_and(|loaded| loaded.editable && loaded.dirty())
        {
            actions = actions.child(
                button(
                    "save-diff-toolbar",
                    "Save",
                    ButtonKind::Primary,
                    theme,
                    cx.listener(|this, _, _, cx| this.save_diff(cx)),
                )
                .px_2(),
            );
        }

        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(58.))
            .px_4()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(segmented)
            .child(fields)
            .child(actions)
    }

    fn field_input(
        &self,
        field: Field,
        prefix: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let state = self.input(field).clone();
        let focused = state.focus.is_focused(window);
        let prefix = SharedString::from(prefix.to_string());
        let mut el = text_field(
            &state,
            theme,
            SharedString::from(format!("field-{field:?}")),
            Some(prefix),
            focused,
            None,
        )
        .flex_1()
        .min_w(px(0.));
        el = el.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                this.focus_field(field, window);
                cx.notify();
            }),
        );
        el.on_key_down(cx.listener(move |this, event, window, cx| {
            this.handle_field_key(field, event, window, cx);
        }))
    }

    fn files_empty_state(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut feature_row = div().flex().items_center().gap_2();
        for (label, color) in [
            ("2-way diff", theme.info),
            ("3-way merge", theme.warning),
            ("folder scan", theme.success),
            ("GitHub PRs", theme.accent),
        ] {
            feature_row = feature_row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().size(px(5.)).rounded_full().bg(color))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_muted)
                            .child(label),
                    ),
            );
        }

        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .w(px(560.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(64.))
                            .rounded(px(18.))
                            .bg(theme.accent_soft)
                            .border_1()
                            .border_color(theme.accent.opacity(0.35))
                            .child(
                                div()
                                    .text_size(px(28.))
                                    .font_weight(Theme::ui_bold())
                                    .text_color(theme.accent)
                                    .child("C"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(Theme::ui_bold())
                            .text_color(theme.text)
                            .child("See exactly what changed"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .text_align(gpui::TextAlign::Center)
                            .child("Pick two files, two folders, a repository or a pull request. Cleave aligns the lines, highlights the words, and keeps the merge decisions in your hands."),
                    )
                    .child(feature_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .mt_2()
                            .child(
                                button(
                                    "empty-pick-left",
                                    "Choose file A",
                                    ButtonKind::Primary,
                                    theme,
                                    cx.listener(|this, _, _, cx| this.pick_file(Field::FileLeft, cx)),
                                ),
                            )
                            .child(
                                button(
                                    "empty-pick-right",
                                    "Choose file B",
                                    ButtonKind::Secondary,
                                    theme,
                                    cx.listener(|this, _, _, cx| this.pick_file(Field::FileRight, cx)),
                                ),
                            )
                            .child(
                                button(
                                    "empty-folders",
                                    "Compare folders",
                                    ButtonKind::Ghost,
                                    theme,
                                    cx.listener(|this, _, _, cx| {
                                        this.mode = Mode::Folders;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(key_hint("F7", theme))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .child("jump between changes once a diff is open"),
                            ),
                    ),
            )
    }

    fn diff_view(
        &self,
        loaded: &LoadedDiff,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        if loaded.is_binary() {
            return div()
                .id("diff-binary")
                .flex_1()
                .min_h(px(0.))
                .child(self.binary_view(loaded, cx));
        }
        let header = self.diff_header(loaded);
        let body = self.diff_body(window, cx);
        div()
            .id("diff-view")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(header)
            .child(body)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|_, _, window, cx| {
                    cx.defer_in(window, |_, _, cx| cx.notify());
                    cx.notify();
                }),
            )
            .on_drag_move::<PaneDrag>(cx.listener(
                |this, event: &gpui::DragMoveEvent<PaneDrag>, window, cx| {
                    let width = f32::from(event.bounds.size.width);
                    if width > 200.0 {
                        let x = f32::from(event.event.position.x - event.bounds.left());
                        this.files.pane_ratio = (x / width).clamp(0.22, 0.78);
                        cx.defer_in(window, |_, _, cx| cx.notify());
                        cx.notify();
                    }
                },
            ))
    }

    fn diff_header(&self, loaded: &LoadedDiff) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let ratio = self.files.pane_ratio.clamp(0.22, 0.78);
        let pane_header = |name: String, label: String, missing: bool, is_left: bool, grow: f32| {
            let mut row = div()
                .flex()
                .items_center()
                .gap_2()
                .flex_basis(px(0.))
                .min_w(px(0.));
            row.style().flex_grow = Some(grow);
            let mut row = row
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .rounded(px(4.))
                        .bg(if is_left {
                            theme.delete_bg
                        } else {
                            theme.add_bg
                        })
                        .text_color(if is_left { theme.danger } else { theme.success })
                        .text_size(px(9.5))
                        .font_weight(Theme::ui_bold())
                        .child(if is_left { "A" } else { "B" }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(Theme::ui_semibold())
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_CODE)
                                .text_color(theme.text_faint)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(label),
                        ),
                );
            if missing {
                row = row.child(badge("missing", theme.danger, theme.delete_bg));
            }
            row
        };

        div()
            .id(SharedString::from(format!(
                "diff-header-{}",
                (ratio * 1000.0) as u32
            )))
            .flex()
            .items_center()
            .gap_1()
            .h(px(46.))
            .px_2()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .child(pane_header(
                loaded.left_name(),
                loaded.left_label.clone(),
                loaded.left_missing,
                true,
                ratio,
            ))
            .child(div().w(px(1.)).h(px(22.)).bg(theme.border))
            .child(pane_header(
                loaded.right_name(),
                loaded.right_label.clone(),
                loaded.right_missing,
                false,
                1.0 - ratio,
            ))
    }
    fn diff_body(&self, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let Some(loaded) = self.files.loaded.as_ref() else {
            return div().id("diff-empty");
        };
        if loaded.diff.rows.is_empty() {
            return div()
                .id("diff-empty")
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme.text_muted)
                .child("Both files are empty");
        }
        let row_count = loaded.diff.rows.len();
        let display = DisplayPrefs::from(&self.settings.editor);
        if display.wrap_lines && row_count <= 4000 {
            let weak = cx.entity().downgrade();
            let mut container = div()
                .id("diff-wrap")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .track_scroll(&self.files.wrap_scroll)
                .bg(theme.background);
            let ratio = self.files.pane_ratio.clamp(0.22, 0.78);
            for index in 0..row_count {
                container = container.child(render_wrapped_row(
                    loaded,
                    index,
                    theme,
                    &weak,
                    display,
                    ratio,
                    1.0 - ratio,
                ));
            }
            return container;
        }
        let viewport = f32::from(window.viewport_size().width);
        let width = (viewport - 16.0).max(600.0);
        let scroll: UniformListScrollHandle = self.files.scroll.clone();
        let weak = cx.entity().downgrade();
        let row_weak = weak.clone();
        div()
            .id("diff-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_scroll()
            .bg(theme.background)
            .child(
                uniform_list(
                    "diff-rows",
                    row_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _window, _cx| {
                        let Some(loaded) = this.files.loaded.as_ref() else {
                            return Vec::new();
                        };
                        let theme = this.theme;
                        let display = DisplayPrefs::from(&this.settings.editor);
                        let viewport = f32::from(_window.viewport_size().width);
                        let ratio = this.files.pane_ratio.clamp(0.22, 0.78);
                        let max_offset = max_h_offset(loaded, &display, viewport, ratio);
                        let h_offset = this.files.h_offset.clamp(0.0, max_offset);
                        range
                            .map(|index| {
                                render_diff_row(
                                    loaded,
                                    index,
                                    theme,
                                    &row_weak,
                                    display,
                                    h_offset,
                                    ratio,
                                    1.0 - ratio,
                                )
                            })
                            .collect()
                    }),
                )
                .w(px(width))
                .h_full()
                .track_scroll(scroll),
            )
    }

    fn binary_view(&self, loaded: &LoadedDiff, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let (left_size, right_size) = loaded.binary.unwrap_or((0, 0));
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(56.))
                    .rounded(px(14.))
                    .bg(theme.modify_bg)
                    .text_size(px(22.))
                    .child("⛁"),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(Theme::ui_bold())
                    .child("Binary file"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child(format!(
                        "{} ({}) ↔ {} ({})",
                        loaded.left_name(),
                        cleave_core::text::format_bytes(left_size),
                        loaded.right_name(),
                        cleave_core::text::format_bytes(right_size)
                    )),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child("Binary contents are compared byte for byte but not displayed."),
            )
            .child(div().mt_2().child(button(
                "binary-back",
                "Compare other files",
                ButtonKind::Secondary,
                theme,
                cx.listener(|this, _, _, cx| this.clear_files(cx)),
            )))
    }

    fn merge_body(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(merge) = self.files.merged.as_ref() else {
            return self.merge_empty_state(window, cx);
        };
        let unresolved = merge.unresolved();
        let conflicts = merge.result.conflict_count();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .h(px(48.))
            .px_3()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(Theme::ui_semibold())
                            .child("Merged result"),
                    )
                    .child(badge(
                        format!("{unresolved} unresolved"),
                        if unresolved == 0 {
                            theme.success
                        } else {
                            theme.warning
                        },
                        if unresolved == 0 {
                            theme.add_bg
                        } else {
                            theme.modify_bg
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child(format!("{conflicts} conflicts")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_faint)
                            .child(merge.ours_path.display().to_string()),
                    )
                    .child(button(
                        "merge-base-diff",
                        "Base ↔ ours",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(|this, _, _, cx| this.diff_base_ours(cx)),
                    ))
                    .child(button(
                        "save-merged",
                        "Save merged",
                        ButtonKind::Primary,
                        theme,
                        cx.listener(|this, _, _, cx| this.save_merged(cx)),
                    )),
            );

        let body = div()
            .id("merge-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p_3()
            .gap_0()
            .children(render_merge_segments(merge, theme, cx));

        let conflict_bar = if conflicts == 0 {
            div()
        } else {
            let current = self.files.current_conflict.min(conflicts - 1);
            let current_resolution = merge.resolutions.get(current).copied().flatten();
            let mut bar = div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(42.))
                .px_3()
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.surface_raised)
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(Theme::ui_bold())
                        .text_color(theme.warning)
                        .child(format!("Conflict {} of {}", current + 1, conflicts)),
                )
                .child(
                    button(
                        "conflict-prev",
                        "‹",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            let count = this
                                .files
                                .merged
                                .as_ref()
                                .map(|merge| merge.result.conflict_count())
                                .unwrap_or(1)
                                .max(1);
                            this.files.current_conflict =
                                (this.files.current_conflict + count - 1) % count;
                            cx.notify();
                        }),
                    )
                    .w(px(24.))
                    .px_0(),
                )
                .child(
                    button(
                        "conflict-next",
                        "›",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            let count = this
                                .files
                                .merged
                                .as_ref()
                                .map(|merge| merge.result.conflict_count())
                                .unwrap_or(1)
                                .max(1);
                            this.files.current_conflict = (this.files.current_conflict + 1) % count;
                            cx.notify();
                        }),
                    )
                    .w(px(24.))
                    .px_0(),
                )
                .child(div().w(px(8.)));
            for (label, value) in [
                ("Ours", Resolution::Ours),
                ("Base", Resolution::Base),
                ("Theirs", Resolution::Theirs),
                ("Both", Resolution::Both),
            ] {
                bar = bar.child(
                    button(
                        SharedString::from(format!("conflict-bar-{label}")),
                        label,
                        if current_resolution == Some(value) {
                            ButtonKind::Primary
                        } else {
                            ButtonKind::Secondary
                        },
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            let index = this.files.current_conflict;
                            this.set_resolution(index, Some(value), cx);
                        }),
                    )
                    .h(px(26.)),
                );
            }
            bar = bar.child(div().flex_1()).child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.text_faint)
                    .child("Resolved conflicts move to the next one automatically"),
            );
            bar
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(header)
            .child(conflict_bar)
            .child(body)
    }

    fn merge_empty_state(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .w(px(480.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(Theme::ui_bold())
                            .child("Three versions, one decision at a time"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .text_align(gpui::TextAlign::Center)
                            .child("Choose the common ancestor, your version and their version. Cleave applies the changes that do not collide and turns the rest into reviewable conflict cards."),
                    )
                    .child(
                        button(
                            "merge-pick-base",
                            "Choose the base file",
                            ButtonKind::Primary,
                            theme,
                            cx.listener(|this, _, _, cx| this.pick_file(Field::FileBase, cx)),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .font_family(FONT_CODE)
                                    .child("base ← common ancestor"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .font_family(FONT_CODE)
                                    .child("ours ← your working file"),
                            ),
                    ),
            )
    }
}

fn render_merge_segments<'a>(
    merge: &'a LoadedMerge,
    theme: Theme,
    cx: &'a mut Context<CleaveApp>,
) -> Vec<Div> {
    let mut out = Vec::new();
    let mut line_number = 1usize;
    let mut conflict_index = 0usize;
    for segment in &merge.result.segments {
        match segment {
            Segment::Lines(lines) => {
                let mut block = div().flex().flex_col();
                for line in lines {
                    block = block.child(merge_line(line_number, line, theme, None));
                    line_number += 1;
                }
                out.push(block);
            }
            Segment::Conflict(conflict) => {
                let index = conflict_index;
                let resolution = merge.resolutions.get(index).copied().flatten();
                conflict_index += 1;
                let mut card = div()
                    .flex()
                    .flex_col()
                    .my_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if resolution.is_some() {
                        theme.success.opacity(0.45)
                    } else {
                        theme.warning.opacity(0.55)
                    })
                    .bg(theme.conflict_bg)
                    .overflow_hidden();
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(30.))
                        .px_3()
                        .bg(theme.surface_raised)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(Theme::ui_bold())
                                        .text_color(theme.warning)
                                        .child(format!("CONFLICT {}", index + 1)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(theme.text_faint)
                                        .child(match resolution {
                                            Some(Resolution::Ours) => "resolved · ours",
                                            Some(Resolution::Theirs) => "resolved · theirs",
                                            Some(Resolution::Base) => "resolved · base",
                                            Some(Resolution::Both) => "resolved · both",
                                            None => "unresolved",
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_family(FONT_CODE)
                                .text_color(theme.text_faint)
                                .child(format!(
                                    "{} / {} / {} lines",
                                    conflict.ours.len(),
                                    conflict.base.len(),
                                    conflict.theirs.len()
                                )),
                        ),
                );
                if let Some(resolution) = resolution {
                    let (label, chosen, label_color, bg) = match resolution {
                        Resolution::Ours => (
                            "RESOLVED · OURS",
                            &conflict.ours,
                            theme.danger,
                            theme.delete_bg,
                        ),
                        Resolution::Theirs => (
                            "RESOLVED · THEIRS",
                            &conflict.theirs,
                            theme.success,
                            theme.add_bg,
                        ),
                        Resolution::Base => (
                            "RESOLVED · BASE",
                            &conflict.base,
                            theme.text_muted,
                            theme.surface_raised,
                        ),
                        Resolution::Both => (
                            "RESOLVED · BOTH",
                            &conflict.ours,
                            theme.info,
                            theme.selection,
                        ),
                    };
                    let mut block = div().flex().flex_col().bg(bg).child(
                        div()
                            .h(px(22.))
                            .px_2()
                            .flex()
                            .items_center()
                            .text_size(px(9.5))
                            .font_weight(Theme::ui_bold())
                            .text_color(label_color)
                            .child(label.to_string()),
                    );
                    for line in chosen.iter().take(10) {
                        block = block.child(
                            div()
                                .px_2()
                                .h(px(19.))
                                .text_size(px(11.5))
                                .font_family(FONT_CODE)
                                .text_color(theme.text)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(line.replace('\t', "    ")),
                        );
                    }
                    if chosen.len() > 10 {
                        block = block.child(
                            div()
                                .px_2()
                                .pb_1()
                                .text_size(px(10.))
                                .text_color(theme.text_faint)
                                .child(format!("+{} more lines", chosen.len() - 10)),
                        );
                    }
                    if let Resolution::Both = resolution {
                        for line in conflict.theirs.iter().take(10) {
                            block = block.child(
                                div()
                                    .px_2()
                                    .h(px(19.))
                                    .text_size(px(11.5))
                                    .font_family(FONT_CODE)
                                    .text_color(theme.text)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .child(line.replace('\t', "    ")),
                            );
                        }
                    }
                    card = card.child(block);
                } else {
                    card = card.child(
                        div()
                            .flex()
                            .gap_0()
                            .child(conflict_column(
                                "OURS",
                                &conflict.ours,
                                theme.danger,
                                theme.delete_bg,
                                theme,
                            ))
                            .child(conflict_column(
                                "BASE",
                                &conflict.base,
                                theme.text_muted,
                                theme.surface_raised,
                                theme,
                            ))
                            .child(conflict_column(
                                "THEIRS",
                                &conflict.theirs,
                                theme.success,
                                theme.add_bg,
                                theme,
                            )),
                    );
                }
                let mut actions = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(theme.border.opacity(0.6));
                for (label, value) in [
                    ("Use ours", Some(Resolution::Ours)),
                    ("Use base", Some(Resolution::Base)),
                    ("Use theirs", Some(Resolution::Theirs)),
                    ("Keep both", Some(Resolution::Both)),
                    ("Clear", None),
                ] {
                    let selected = value.is_some() && resolution == value;
                    actions = actions.child(
                        button(
                            SharedString::from(format!(
                                "resolve-{index}-{}",
                                label.replace(' ', "-")
                            )),
                            label,
                            if selected {
                                ButtonKind::Primary
                            } else if label == "Clear" {
                                ButtonKind::Danger
                            } else {
                                ButtonKind::Secondary
                            },
                            theme,
                            cx.listener(move |this, _, _, cx| {
                                this.set_resolution(index, value, cx);
                            }),
                        )
                        .h(px(26.))
                        .px_2(),
                    );
                }
                card = card.child(actions);
                out.push(card);
                // The resolved block contributes its chosen lines to the
                // numbering, so the preview stays honest.
                line_number += match resolution {
                    Some(Resolution::Ours) => conflict.ours.len(),
                    Some(Resolution::Theirs) => conflict.theirs.len(),
                    Some(Resolution::Base) => conflict.base.len(),
                    Some(Resolution::Both) => conflict.ours.len() + conflict.theirs.len(),
                    None => conflict.ours.len() + conflict.base.len() + conflict.theirs.len() + 3,
                };
            }
        }
    }
    out
}

fn conflict_column(
    label: &str,
    lines: &[String],
    label_color: gpui::Hsla,
    bg: gpui::Hsla,
    theme: Theme,
) -> Div {
    let mut column = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .bg(bg)
        .border_r_1()
        .border_color(theme.border.opacity(0.5))
        .child(
            div()
                .h(px(22.))
                .px_2()
                .flex()
                .items_center()
                .text_size(px(9.5))
                .font_weight(Theme::ui_bold())
                .text_color(label_color)
                .child(label.to_string()),
        );
    let max = 10;
    for line in lines.iter().take(max) {
        column = column.child(
            div()
                .px_2()
                .h(px(19.))
                .text_size(px(11.5))
                .font_family(FONT_CODE)
                .text_color(theme.text)
                .whitespace_nowrap()
                .overflow_hidden()
                .child(line.replace('\t', "    ")),
        );
    }
    if lines.len() > max {
        column = column.child(
            div()
                .px_2()
                .h(px(18.))
                .text_size(px(10.))
                .text_color(theme.text_faint)
                .child(format!("+{} more lines", lines.len() - max)),
        );
    }
    if lines.is_empty() {
        column = column.child(
            div()
                .px_2()
                .h(px(19.))
                .text_size(px(10.5))
                .text_color(theme.text_faint)
                .child("(no lines)"),
        );
    }
    column
}

fn merge_line(number: usize, line: &str, theme: Theme, bg: Option<gpui::Hsla>) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .h(px(19.))
        .min_w(px(0.))
        .when_some(bg, |this, bg| this.bg(bg));
    row = row
        .child(
            div()
                .w(px(46.))
                .flex_shrink_0()
                .pr_2()
                .flex()
                .justify_end()
                .text_size(px(10.))
                .font_family(FONT_CODE)
                .text_color(theme.gutter)
                .child(number.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_size(px(11.5))
                .font_family(FONT_CODE)
                .text_color(theme.text)
                .child(line.replace('\t', "    ")),
        );
    row
}

fn render_wrapped_row(
    loaded: &LoadedDiff,
    index: usize,
    theme: Theme,
    weak: &gpui::WeakEntity<CleaveApp>,
    display: DisplayPrefs,
    grow_left: f32,
    grow_right: f32,
) -> Div {
    let Some(row) = loaded.diff.rows.get(index) else {
        return div();
    };
    let (left_bg, right_bg) = match row.kind {
        RowKind::Equal => (theme.background, theme.background),
        RowKind::Replace => (theme.delete_bg, theme.add_bg),
        RowKind::Delete => (theme.delete_bg, theme.surface_raised.opacity(0.35)),
        RowKind::Insert => (theme.surface_raised.opacity(0.35), theme.add_bg),
    };
    let (left_word, right_word) = if row.kind == RowKind::Replace {
        loaded.diff.word_highlights(index).unwrap_or_default()
    } else {
        (Vec::new(), Vec::new())
    };
    let left_line = row.left.and_then(|i| loaded.diff.left_lines.get(i));
    let right_line = row.right.and_then(|i| loaded.diff.right_lines.get(i));
    let left_spans = row
        .left
        .and_then(|i| loaded.left_spans.get(i))
        .map(|spans| spans.as_slice())
        .unwrap_or(&[]);
    let right_spans = row
        .right
        .and_then(|i| loaded.right_spans.get(i))
        .map(|spans| spans.as_slice())
        .unwrap_or(&[]);
    let marker_left = match row.kind {
        RowKind::Equal => " ",
        RowKind::Delete | RowKind::Replace => "−",
        RowKind::Insert => " ",
    };
    let marker_right = match row.kind {
        RowKind::Equal => " ",
        RowKind::Insert | RowKind::Replace => "+",
        RowKind::Delete => " ",
    };
    let hunk = loaded
        .diff
        .hunks
        .iter()
        .find(|hunk| index >= hunk.row_start && index < hunk.row_end);
    let gutter_bg = match row.kind {
        RowKind::Equal => theme.background,
        RowKind::Delete => theme.delete_bg,
        RowKind::Insert => theme.add_bg,
        RowKind::Replace => theme.modify_bg,
    };
    let mut gutter = div()
        .id(SharedString::from(format!("wrap-gutter-{index}")))
        .w(px(46.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .cursor(gpui::CursorStyle::ResizeLeftRight)
        .on_drag(PaneDrag, |_, _, _, cx| cx.new(|_| PaneDragPreview))
        .bg(gutter_bg);
    if let Some(hunk) = hunk
        && loaded.editable
        && index == hunk.row_start
    {
        let hunk_index = loaded
            .diff
            .hunks
            .iter()
            .position(|candidate| candidate.row_start == hunk.row_start)
            .unwrap_or(0);
        if hunk.left_len > 0 {
            gutter = gutter.child(hunk_arrow(
                hunk_index,
                CopyDirection::LeftToRight,
                "→",
                theme,
                weak.clone(),
            ));
        }
        if hunk.right_len > 0 {
            gutter = gutter.child(hunk_arrow(
                hunk_index,
                CopyDirection::RightToLeft,
                "←",
                theme,
                weak.clone(),
            ));
        }
    }

    div()
        .flex()
        .w_full()
        .border_b_1()
        .border_color(theme.border.opacity(0.18))
        .child(wrapped_side(
            row.left,
            left_line,
            left_spans,
            &left_word,
            left_bg,
            theme,
            marker_left,
            row.kind == RowKind::Delete,
            display,
            grow_left,
        ))
        .child(gutter)
        .child(wrapped_side(
            row.right,
            right_line,
            right_spans,
            &right_word,
            right_bg,
            theme,
            marker_right,
            false,
            display,
            grow_right,
        ))
}

#[allow(clippy::too_many_arguments)]
fn wrapped_side(
    line_index: Option<usize>,
    line: Option<&String>,
    spans: &[TokenSpan],
    changed: &[Range<usize>],
    bg: gpui::Hsla,
    theme: Theme,
    marker: &str,
    is_delete: bool,
    display: DisplayPrefs,
    grow: f32,
) -> Div {
    let mut side = div()
        .flex()
        .items_start()
        .flex_basis(px(0.))
        .min_w(px(0.))
        .bg(bg)
        .child(
            div()
                .w(px(if display.show_line_numbers { 48. } else { 10. }))
                .flex_shrink_0()
                .pr_2()
                .pt(px(3.))
                .flex()
                .justify_end()
                .text_size(px((display.font_size - 1.0).max(8.0)))
                .font_family(FONT_CODE)
                .text_color(theme.gutter)
                .child(match line_index {
                    Some(index) if display.show_line_numbers => (index + 1).to_string(),
                    _ => String::new(),
                }),
        )
        .child(
            div()
                .w(px(18.))
                .flex_shrink_0()
                .pt(px(2.))
                .flex()
                .justify_center()
                .text_size(px((display.font_size - 0.5).max(9.0)))
                .font_family(FONT_CODE)
                .text_color(if is_delete {
                    theme.danger
                } else {
                    theme.success
                })
                .child(marker.to_string()),
        );
    side.style().flex_grow = Some(grow);
    if let Some(line) = line {
        side = side.child(wrapped_code_line(
            line,
            spans,
            changed,
            theme,
            display,
            if is_delete {
                theme.delete_word
            } else {
                theme.add_word
            },
        ));
    } else if line_index.is_none() {
        side = side.child(
            div()
                .flex_1()
                .min_h(px(display.row_height))
                .bg(theme.surface.opacity(0.15)),
        );
    }
    side
}

fn wrapped_code_line(
    line: &str,
    spans: &[TokenSpan],
    changed: &[Range<usize>],
    theme: Theme,
    display: DisplayPrefs,
    changed_bg: gpui::Hsla,
) -> Div {
    let spans = if display.syntax_highlighting {
        spans
    } else {
        &[]
    };
    let segments = styled_segments(line, spans, changed, theme);
    if line.is_empty() {
        return div().flex_1().min_w(px(0.)).child(" ");
    }
    let runs: Vec<TextRun> = segments
        .into_iter()
        .filter(|segment| !segment.text.is_empty())
        .map(|segment| TextRun {
            len: segment.text.len(),
            font: gpui::font(FONT_CODE),
            color: segment.color,
            background_color: segment.changed.then_some(changed_bg),
            underline: None,
            strikethrough: None,
        })
        .collect();
    let text = if display.show_whitespace {
        line.replace(' ', ".")
    } else {
        line.to_string()
    };
    div()
        .flex_1()
        .min_w(px(0.))
        .pr_2()
        .pt(px(2.))
        .whitespace_normal()
        .text_color(theme.text)
        .text_size(px(display.font_size))
        .font_family(FONT_CODE)
        .child(StyledText::new(text).with_runs(runs))
}

#[allow(clippy::too_many_arguments)]
fn render_diff_row(
    loaded: &LoadedDiff,
    index: usize,
    theme: Theme,
    weak: &gpui::WeakEntity<CleaveApp>,
    display: DisplayPrefs,
    h_offset: f32,
    grow_left: f32,
    grow_right: f32,
) -> Div {
    let Some(row) = loaded.diff.rows.get(index) else {
        return div();
    };
    let (left_bg, right_bg) = match row.kind {
        RowKind::Equal => (theme.background, theme.background),
        RowKind::Replace => (theme.delete_bg, theme.add_bg),
        RowKind::Delete => (theme.delete_bg, theme.surface_raised.opacity(0.35)),
        RowKind::Insert => (theme.surface_raised.opacity(0.35), theme.add_bg),
    };
    let (left_word, right_word) = if row.kind == RowKind::Replace {
        loaded.diff.word_highlights(index).unwrap_or_default()
    } else {
        (Vec::new(), Vec::new())
    };
    let left_line = row.left.and_then(|i| loaded.diff.left_lines.get(i));
    let right_line = row.right.and_then(|i| loaded.diff.right_lines.get(i));
    let left_spans = row
        .left
        .and_then(|i| loaded.left_spans.get(i))
        .map(|spans| spans.as_slice())
        .unwrap_or(&[]);
    let right_spans = row
        .right
        .and_then(|i| loaded.right_spans.get(i))
        .map(|spans| spans.as_slice())
        .unwrap_or(&[]);
    let marker_left = match row.kind {
        RowKind::Equal => " ",
        RowKind::Delete | RowKind::Replace => "−",
        RowKind::Insert => " ",
    };
    let marker_right = match row.kind {
        RowKind::Equal => " ",
        RowKind::Insert | RowKind::Replace => "+",
        RowKind::Delete => " ",
    };
    let hunk = loaded
        .diff
        .hunks
        .iter()
        .find(|hunk| index >= hunk.row_start && index < hunk.row_end);
    let gutter_bg = match row.kind {
        RowKind::Equal => theme.background,
        RowKind::Delete => theme.delete_bg,
        RowKind::Insert => theme.add_bg,
        RowKind::Replace => theme.modify_bg,
    };
    let mut gutter = div()
        .id(SharedString::from(format!("diff-gutter-{index}")))
        .w(px(46.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .cursor(gpui::CursorStyle::ResizeLeftRight)
        .on_drag(PaneDrag, |_, _, _, cx| cx.new(|_| PaneDragPreview))
        .bg(gutter_bg);
    if let Some(hunk) = hunk
        && loaded.editable
    {
        // The copy arrows sit in the middle of the change block.
        let arrow_row = hunk.row_start + (hunk.row_end - hunk.row_start - 1) / 2;
        if index == arrow_row {
            let hunk_index = loaded
                .diff
                .hunks
                .iter()
                .position(|candidate| candidate.row_start == hunk.row_start)
                .unwrap_or(0);
            if hunk.left_len > 0 {
                gutter = gutter.child(hunk_arrow(
                    hunk_index,
                    CopyDirection::LeftToRight,
                    "→",
                    theme,
                    weak.clone(),
                ));
            }
            if hunk.right_len > 0 {
                gutter = gutter.child(hunk_arrow(
                    hunk_index,
                    CopyDirection::RightToLeft,
                    "←",
                    theme,
                    weak.clone(),
                ));
            }
        }
    }

    div()
        .flex()
        .w_full()
        .h(px(display.row_height))
        .border_b_1()
        .border_color(theme.border.opacity(0.18))
        .child(diff_side(
            row.left,
            left_line,
            left_spans,
            &left_word,
            left_bg,
            theme,
            marker_left,
            row.kind == RowKind::Delete,
            true,
            display,
            h_offset,
            grow_left,
        ))
        .child(gutter)
        .child(diff_side(
            row.right,
            right_line,
            right_spans,
            &right_word,
            right_bg,
            theme,
            marker_right,
            false,
            false,
            display,
            h_offset,
            grow_right,
        ))
}

fn hunk_arrow(
    hunk_index: usize,
    direction: CopyDirection,
    glyph: &str,
    theme: Theme,
    weak: gpui::WeakEntity<CleaveApp>,
) -> gpui::Stateful<Div> {
    div()
        .id(SharedString::from(format!(
            "hunk-arrow-{hunk_index}-{:?}",
            direction
        )))
        .flex()
        .items_center()
        .justify_center()
        .w(px(20.))
        .h(px(18.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme.accent.opacity(0.5))
        .bg(theme.surface)
        .text_color(theme.accent)
        .text_size(px(12.))
        .font_family(FONT_CODE)
        .cursor_pointer()
        .hover(move |style| {
            style
                .bg(theme.accent)
                .text_color(theme.accent_text)
                .border_color(theme.accent)
        })
        .on_click(move |_, _, app| {
            weak.update(app, |this, cx| {
                this.apply_hunk(hunk_index, direction, cx);
            })
            .ok();
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(glyph.to_string())
}

#[allow(clippy::too_many_arguments)]
fn diff_side(
    line_index: Option<usize>,
    line: Option<&String>,
    spans: &[TokenSpan],
    changed: &[Range<usize>],
    bg: gpui::Hsla,
    theme: Theme,
    marker: &str,
    is_delete: bool,
    is_left: bool,
    display: DisplayPrefs,
    h_offset: f32,
    grow: f32,
) -> Div {
    let mut side = div()
        .flex()
        .items_center()
        .flex_basis(px(0.))
        .min_w(px(0.))
        .h_full()
        .bg(bg)
        .child(
            div()
                .w(px(if display.show_line_numbers { 48. } else { 10. }))
                .flex_shrink_0()
                .pr_2()
                .flex()
                .justify_end()
                .text_size(px((display.font_size - 1.0).max(8.0)))
                .font_family(FONT_CODE)
                .text_color(theme.gutter)
                .child(match line_index {
                    Some(index) if display.show_line_numbers => (index + 1).to_string(),
                    _ => String::new(),
                }),
        )
        .child(
            div()
                .w(px(18.))
                .flex_shrink_0()
                .flex()
                .justify_center()
                .text_size(px((display.font_size - 0.5).max(9.0)))
                .font_family(FONT_CODE)
                .text_color(if is_delete {
                    theme.danger
                } else {
                    theme.success
                })
                .child(marker.to_string()),
        );
    side.style().flex_grow = Some(grow);
    if let Some(line) = line {
        side = side.child(code_line(
            line,
            spans,
            changed,
            theme,
            if is_left {
                theme.delete_word
            } else {
                theme.add_word
            },
            display,
            h_offset,
        ));
    } else if line_index.is_none() {
        side = side.child(div().flex_1().h_full().bg(theme.surface.opacity(0.15)));
    }
    side
}

fn code_line(
    line: &str,
    spans: &[TokenSpan],
    changed: &[Range<usize>],
    theme: Theme,
    changed_bg: gpui::Hsla,
    display: DisplayPrefs,
    h_offset: f32,
) -> Div {
    let spans = if display.syntax_highlighting {
        spans
    } else {
        &[]
    };
    let segments = styled_segments(line, spans, changed, theme);
    let row = div()
        .flex()
        .items_center()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_hidden()
        .pl_1();
    if segments.is_empty() {
        return row.child(" ");
    }
    let mut content = div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .ml(px(-h_offset));
    for segment in segments {
        let mut text = segment.text.replace('\t', &" ".repeat(display.tab_width));
        if display.show_whitespace {
            text = text.replace(' ', "·");
        }
        if text.is_empty() {
            continue;
        }
        let mut child = div()
            .whitespace_nowrap()
            .flex_shrink_0()
            .text_size(px(display.font_size))
            .font_family(FONT_CODE)
            .text_color(segment.color);
        if segment.changed {
            child = child.bg(changed_bg);
        }
        content = content.child(child.child(text));
    }
    row.child(content)
}

struct StyledSegment {
    text: String,
    color: gpui::Hsla,
    changed: bool,
}

fn styled_segments(
    line: &str,
    spans: &[TokenSpan],
    changed: &[Range<usize>],
    theme: Theme,
) -> Vec<StyledSegment> {
    if line.is_empty() {
        return Vec::new();
    }
    let mut boundaries: Vec<usize> = vec![0, line.len()];
    for span in spans {
        boundaries.push(span.start.min(line.len()));
        boundaries.push(span.end.min(line.len()));
    }
    for range in changed {
        boundaries.push(range.start.min(line.len()));
        boundaries.push(range.end.min(line.len()));
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries.retain(|index| line.is_char_boundary(*index));
    let mut segments: Vec<StyledSegment> = Vec::new();
    for pair in boundaries.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start >= end {
            continue;
        }
        let kind = spans
            .iter()
            .find(|span| span.start <= start && end <= span.end)
            .map(|span| span.kind);
        let color = match kind {
            Some(TokenKind::Keyword) => theme.code_keyword,
            Some(TokenKind::String) => theme.code_string,
            Some(TokenKind::Comment) => theme.code_comment,
            Some(TokenKind::Number) => theme.code_number,
            Some(TokenKind::Type) => theme.code_type,
            Some(TokenKind::Function) => theme.code_function,
            Some(TokenKind::Property) => theme.code_property,
            Some(TokenKind::Tag) => theme.code_tag,
            Some(TokenKind::Operator) | None => theme.text,
        };
        let is_changed = changed
            .iter()
            .any(|range| range.start < end && start < range.end);
        let text = line[start..end].to_string();
        if let Some(last) = segments.last_mut()
            && last.color == color
            && last.changed == is_changed
        {
            last.text.push_str(&text);
            continue;
        }
        segments.push(StyledSegment {
            text,
            color,
            changed: is_changed,
        });
    }
    segments
}
