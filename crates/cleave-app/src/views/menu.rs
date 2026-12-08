// SPDX-License-Identifier: GPL-3.0-or-later

//! The application menu and About window.

use std::path::Path;
use std::process::Command;

use gpui::{Div, MouseButton, Window, div, prelude::*, px};

use crate::app::{CleaveApp, Mode, Status};
use crate::theme::{FONT_CODE, Theme, ThemeMode};
use crate::ui::{ButtonKind, button};

impl CleaveApp {
    pub fn open_app_menu(&mut self, cx: &mut Context<Self>) {
        self.app_menu_open = true;
        self.about_open = false;
        self.prefs_open = false;
        self.shortcuts_open = false;
        self.status_menu = None;
        cx.notify();
    }

    pub fn close_app_menu(&mut self, cx: &mut Context<Self>) {
        self.app_menu_open = false;
        cx.notify();
    }

    pub fn open_about(&mut self, cx: &mut Context<Self>) {
        self.app_menu_open = false;
        self.about_open = true;
        cx.notify();
    }

    pub fn close_about(&mut self, cx: &mut Context<Self>) {
        self.about_open = false;
        cx.notify();
    }

    pub fn render_app_menu(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let settings = &self.settings.editor;
        let light_theme = self.settings.theme == ThemeMode::Light;
        let mut panel = div()
            .id("app-menu-panel")
            .absolute()
            .top(px(58.))
            .right(px(14.))
            .w(px(286.))
            .max_h(px(540.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .p_2()
            .rounded(px(9.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            );

        panel = panel
            .child(menu_item(
                "menu-save-as",
                "Save As…",
                None,
                None,
                theme,
                cx.listener(|this, _, _, cx| this.save_as(cx)),
            ))
            .child(menu_item(
                "menu-save-all",
                "Save All",
                Some("Ctrl+S"),
                None,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.save_diff(cx);
                    this.app_menu_open = false;
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-revert",
                "Revert Files…",
                None,
                None,
                theme,
                cx.listener(|this, _, _, cx| this.revert_files(cx)),
            ))
            .child(menu_item(
                "menu-external",
                "Open Externally",
                None,
                None,
                theme,
                cx.listener(|this, _, _, cx| this.open_externally(cx)),
            ))
            .child(menu_separator(theme))
            .child(menu_item(
                "menu-refresh",
                "Refresh Comparison",
                Some("F5"),
                None,
                theme,
                cx.listener(|this, _, _, cx| this.refresh_comparison(cx)),
            ))
            .child(menu_item(
                "menu-find",
                "Find…",
                Some("Ctrl+F"),
                None,
                theme,
                cx.listener(|this, _, window, cx| this.open_find(window, cx)),
            ))
            .child(menu_item(
                "menu-preferences",
                "Preferences",
                Some("Ctrl+,"),
                None,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.app_menu_open = false;
                    this.open_preferences(cx);
                }),
            ))
            .child(menu_item(
                "menu-shortcuts",
                "Keyboard Shortcuts",
                Some("F1"),
                None,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.app_menu_open = false;
                    this.open_shortcuts(cx);
                }),
            ))
            .child(menu_separator(theme))
            .child(menu_section("View", theme))
            .child(menu_item(
                "menu-view-lines",
                "Line Numbers",
                None,
                Some(settings.show_line_numbers),
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.show_line_numbers =
                        !this.settings.editor.show_line_numbers;
                    this.save_settings();
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-view-whitespace",
                "Show Whitespace",
                None,
                Some(settings.show_whitespace),
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.show_whitespace = !this.settings.editor.show_whitespace;
                    this.save_settings();
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-view-wrap",
                "Wrap Long Lines",
                None,
                Some(settings.wrap_lines),
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.wrap_lines = !this.settings.editor.wrap_lines;
                    this.save_settings();
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-view-syntax",
                "Syntax Highlighting",
                None,
                Some(settings.syntax_highlighting),
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.syntax_highlighting =
                        !this.settings.editor.syntax_highlighting;
                    this.save_settings();
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-remember",
                "Remember This Comparison",
                None,
                Some(self.remember_session),
                theme,
                cx.listener(|this, _, _, cx| {
                    this.remember_session = !this.remember_session;
                    if !this.remember_session {
                        crate::session::clear();
                    }
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-light-theme",
                "Light Theme",
                None,
                Some(light_theme),
                theme,
                cx.listener(|this, _, _, cx| {
                    let next = if this.settings.theme == ThemeMode::Light {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    this.apply_theme(next, cx);
                }),
            ))
            .child(menu_separator(theme))
            .child(menu_section("Comparison", theme))
            .child(menu_item(
                "menu-prev-hunk",
                "Previous Change",
                Some("Shift+F7"),
                None,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.previous_hunk();
                    this.app_menu_open = false;
                    cx.notify();
                }),
            ))
            .child(menu_item(
                "menu-next-hunk",
                "Next Change",
                Some("F7"),
                None,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.next_hunk();
                    this.app_menu_open = false;
                    cx.notify();
                }),
            ))
            .child(menu_separator(theme))
            .child(menu_item(
                "menu-help",
                "Help",
                None,
                None,
                theme,
                cx.listener(|this, _, _, cx| this.open_help(cx)),
            ))
            .child(menu_item(
                "menu-about",
                "About Cleave",
                None,
                None,
                theme,
                cx.listener(|this, _, _, cx| this.open_about(cx)),
            ))
            .child(menu_item(
                "menu-quit",
                "Quit",
                Some("Ctrl+Q"),
                None,
                theme,
                cx.listener(|this, _, window, cx| this.request_quit(window, cx)),
            ));

        div()
            .id("app-menu-backdrop")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_app_menu(cx)),
            )
            .child(panel)
    }

    pub fn render_close_dialog(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let loaded = self.files.loaded.as_ref();
        let mut docs = div().flex().flex_col().gap_1();
        if let Some(loaded) = loaded {
            if loaded.left_dirty && loaded.editable {
                docs = docs.child(close_doc_row("A", &loaded.left_name(), theme));
            }
            if loaded.right_dirty && loaded.editable {
                docs = docs.child(close_doc_row("B", &loaded.right_name(), theme));
            }
        }
        if self.files.merged.is_some() {
            docs = docs.child(close_doc_row("M", "merged output", theme));
        }
        let remember = self.remember_session;
        let card = div()
            .id("close-card")
            .flex()
            .flex_col()
            .w(px(500.))
            .gap_3()
            .p_4()
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(Theme::ui_bold())
                    .child("Save changes before closing?"),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_muted)
                    .child("If you don't save, changes will be permanently lost."),
            )
            .child(docs)
            .child(
                div()
                    .id("remember-session")
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(30.))
                    .px_2()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.remember_session = !this.remember_session;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(if remember {
                                theme.accent
                            } else {
                                theme.border_strong
                            })
                            .bg(if remember {
                                theme.accent
                            } else {
                                theme.surface
                            })
                            .text_color(theme.accent_text)
                            .text_size(px(10.))
                            .child(if remember { "✓" } else { "" }),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text)
                            .child("Remember this comparison for the next launch"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        button(
                            "close-without-save",
                            "Close without Saving",
                            ButtonKind::Danger,
                            theme,
                            cx.listener(|this, _, _, cx| this.discard_and_close(cx)),
                        )
                        .h(px(30.)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                button(
                                    "close-cancel",
                                    "Cancel",
                                    ButtonKind::Ghost,
                                    theme,
                                    cx.listener(|this, _, _, cx| this.cancel_close(cx)),
                                )
                                .h(px(30.)),
                            )
                            .child(
                                button(
                                    "close-save",
                                    "Save",
                                    ButtonKind::Primary,
                                    theme,
                                    cx.listener(|this, _, _, cx| this.save_and_close(cx)),
                                )
                                .h(px(30.)),
                            ),
                    ),
            );

        div()
            .id("close-backdrop")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.backdrop)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.cancel_close(cx)),
            )
            .child(card)
    }

    pub fn request_quit(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.app_menu_open = false;
        if self.force_close {
            cx.quit();
            return;
        }
        if self.close_dialog_open {
            return;
        }
        if self.has_unsaved() {
            self.close_dialog_open = true;
            cx.notify();
            return;
        }
        self.persist_session();
        self.force_close = true;
        cx.quit();
    }

    pub fn should_close_window(&mut self, cx: &mut Context<Self>) -> bool {
        if self.force_close {
            return true;
        }
        if self.close_dialog_open {
            return false;
        }
        if self.has_unsaved() {
            self.close_dialog_open = true;
            self.app_menu_open = false;
            cx.notify();
            return false;
        }
        self.persist_session();
        true
    }

    pub fn save_and_close(&mut self, cx: &mut Context<Self>) {
        if self.files.merged.is_some() {
            self.save_merged(cx);
        } else {
            self.save_diff(cx);
        }
        if self.has_unsaved() {
            self.close_dialog_open = true;
            cx.notify();
            return;
        }
        self.persist_session();
        self.force_close = true;
        self.close_dialog_open = false;
        cx.quit();
    }

    pub fn discard_and_close(&mut self, cx: &mut Context<Self>) {
        self.persist_session();
        self.force_close = true;
        self.close_dialog_open = false;
        cx.quit();
    }

    pub fn cancel_close(&mut self, cx: &mut Context<Self>) {
        self.close_dialog_open = false;
        cx.notify();
    }

    fn has_unsaved(&self) -> bool {
        if self
            .files
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.dirty())
        {
            return true;
        }
        if let Some(merge) = self.files.merged.as_ref() {
            return std::fs::read_to_string(&merge.ours_path)
                .map(|ours| ours != merge.output)
                .unwrap_or(true);
        }
        false
    }

    fn persist_session(&self) {
        if !self.remember_session {
            crate::session::clear();
            return;
        }
        let (left, right, base) = if let Some(loaded) = self.files.loaded.as_ref() {
            (
                loaded
                    .left_path
                    .as_ref()
                    .map(|path| absolute_path(path))
                    .unwrap_or_else(|| self.files.left.trimmed().to_string()),
                loaded
                    .right_path
                    .as_ref()
                    .map(|path| absolute_path(path))
                    .unwrap_or_else(|| self.files.right.trimmed().to_string()),
                absolute_path(std::path::Path::new(self.files.base.trimmed())),
            )
        } else {
            (
                absolute_path(std::path::Path::new(self.files.left.trimmed())),
                absolute_path(std::path::Path::new(self.files.right.trimmed())),
                absolute_path(std::path::Path::new(self.files.base.trimmed())),
            )
        };
        if left.is_empty() && right.is_empty() {
            crate::session::clear();
            return;
        }
        let _ = crate::session::save(&crate::session::Session {
            left,
            right,
            base,
            pane_ratio: self.files.pane_ratio,
        });
    }

    pub fn restore_session(&mut self, cx: &mut Context<Self>) {
        if self.mode != Mode::Files
            || self.files.loaded.is_some()
            || !self.files.left.trimmed().is_empty()
            || !self.files.right.trimmed().is_empty()
            || std::env::args().count() > 1
        {
            return;
        }
        let Some(session) = crate::session::load() else {
            return;
        };
        if session.left.is_empty() && session.right.is_empty() {
            return;
        }
        self.files.left.set(session.left);
        self.files.right.set(session.right);
        self.files.base.set(session.base.clone());
        self.files.pane_ratio = session.pane_ratio.clamp(0.22, 0.78);
        self.files.merge = !session.base.is_empty();
        if self.files.merge {
            self.merge_files();
        } else {
            self.compare_files();
        }
        if self.files.loaded.is_some() {
            self.status = Status::info("Restored the previous comparison");
        }
        cx.notify();
    }

    pub fn render_about(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let card = div()
            .id("about-card")
            .flex()
            .flex_col()
            .w(px(460.))
            .p_4()
            .gap_3()
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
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
                            .size(px(38.))
                            .rounded(px(9.))
                            .bg(theme.accent)
                            .text_color(theme.accent_text)
                            .text_size(px(19.))
                            .font_weight(Theme::ui_bold())
                            .child("C"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(Theme::ui_bold())
                                    .child("Cleave"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_family(FONT_CODE)
                                    .text_color(theme.text_muted)
                                    .child(format!("{} · GPL-3.0-or-later", cleave_core::VERSION)),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child("Visual diff and merge for files, folders, version control and GitHub. Built in pure Rust with GPUI."),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child("Author · Abhishek razy")
                    .child("Contributors · DeepSeek")
                    .child("https://github.com/Abhishekrazy/cleave"),
            )
            .child(
                div().flex().justify_end().child(
                    button(
                        "about-close",
                        "Close",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(|this, _, _, cx| this.close_about(cx)),
                    )
                    .h(px(28.)),
                ),
            );

        div()
            .id("about-backdrop")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.backdrop)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_about(cx)),
            )
            .child(card)
    }

    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.loaded.is_none() {
            self.app_menu_open = false;
            self.status = Status::info("Open a diff first");
            cx.notify();
            return;
        }
        self.find_open = true;
        self.app_menu_open = false;
        self.about_open = false;
        window.focus(&self.find_query.focus);
        self.refresh_find();
        cx.notify();
    }

    pub fn close_find(&mut self, cx: &mut Context<Self>) {
        self.find_open = false;
        self.find_matches.clear();
        self.find_index = 0;
        cx.notify();
    }

    pub fn refresh_find(&mut self) {
        self.find_matches.clear();
        self.find_index = 0;
        let query = self.find_query.value.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let Some(loaded) = self.files.loaded.as_ref() else {
            return;
        };
        for (index, row) in loaded.diff.rows.iter().enumerate() {
            let left = row
                .left
                .and_then(|line| loaded.diff.left_lines.get(line))
                .map(|line| line.to_lowercase())
                .unwrap_or_default();
            let right = row
                .right
                .and_then(|line| loaded.diff.right_lines.get(line))
                .map(|line| line.to_lowercase())
                .unwrap_or_default();
            if left.contains(&query) || right.contains(&query) {
                self.find_matches.push(index);
            }
        }
        if let Some(row) = self.find_matches.first().copied() {
            self.scroll_to_find_row(row);
        }
    }

    pub fn find_next(&mut self) {
        if self.find_matches.is_empty() {
            self.refresh_find();
        }
        if self.find_matches.is_empty() {
            self.status = Status::info("No matches");
            return;
        }
        self.find_index = (self.find_index + 1) % self.find_matches.len();
        let row = self.find_matches[self.find_index];
        self.scroll_to_find_row(row);
    }

    pub fn find_previous(&mut self) {
        if self.find_matches.is_empty() {
            self.refresh_find();
        }
        if self.find_matches.is_empty() {
            self.status = Status::info("No matches");
            return;
        }
        let count = self.find_matches.len();
        self.find_index = (self.find_index + count - 1) % count;
        let row = self.find_matches[self.find_index];
        self.scroll_to_find_row(row);
    }

    fn scroll_to_find_row(&mut self, row: usize) {
        let Some(loaded) = self.files.loaded.as_ref() else {
            return;
        };
        if let Some(diff_row) = loaded.diff.rows.get(row)
            && let Some(line) = diff_row.left.or(diff_row.right)
        {
            self.current_line = line + 1;
        }
        if self.settings.editor.wrap_lines {
            self.files.wrap_scroll.scroll_to_item(row);
        } else {
            self.files
                .scroll
                .scroll_to_item(row, gpui::ScrollStrategy::Top);
        }
    }

    pub fn save_as(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.files.loaded.as_ref() else {
            self.status = Status::error("Open a file comparison first");
            self.app_menu_open = false;
            cx.notify();
            return;
        };
        let left = !loaded.right_dirty;
        let suggested = if left {
            loaded.left_path.as_ref()
        } else {
            loaded.right_path.as_ref()
        }
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .map(|name| name.to_string())
        .unwrap_or_else(|| "cleave-saved.txt".to_string());

        let mut dialog = rfd::FileDialog::new().set_file_name(&suggested);
        if let Some(parent) = if left {
            loaded.left_path.as_ref()
        } else {
            loaded.right_path.as_ref()
        }
        .and_then(|path| path.parent())
        {
            dialog = dialog.set_directory(parent);
        }
        let Some(destination) = dialog.save_file() else {
            return;
        };
        let result = loaded.save_side_as(&destination, left);
        self.app_menu_open = false;
        match result {
            Ok(()) => {
                self.status = Status::success(format!(
                    "Saved {} to {}",
                    if left { "A" } else { "B" },
                    destination.display()
                ));
            }
            Err(error) => self.status = Status::error(error),
        }
        cx.notify();
    }

    pub fn revert_files(&mut self, cx: &mut Context<Self>) {
        self.app_menu_open = false;
        if self.mode == Mode::Files {
            self.reload_file_comparison(cx);
        } else if self.mode == Mode::Folders {
            self.compare_folders();
        } else if self.mode == Mode::Git {
            self.reload_repo(cx);
        }
        cx.notify();
    }

    fn reload_file_comparison(&mut self, cx: &mut Context<Self>) {
        if self.files.merge {
            self.merge_files();
            return;
        }
        if self.files.path_mode {
            self.status = Status::info("Use the Git tab to refresh a snapshot");
            return;
        }
        let paths = self
            .files
            .loaded
            .as_ref()
            .map(|loaded| (loaded.left_path.clone(), loaded.right_path.clone()));
        if let Some((left, right)) = paths
            && (left.is_some() || right.is_some())
        {
            self.open_paths_diff(left, right, cx);
        } else {
            self.compare_files();
        }
    }

    pub fn refresh_comparison(&mut self, cx: &mut Context<Self>) {
        self.app_menu_open = false;
        match self.mode {
            Mode::Files => self.reload_file_comparison(cx),
            Mode::Folders => self.compare_folders(),
            Mode::Git => self.reload_repo(cx),
            Mode::GitHub => self.refresh_pulls(cx),
        }
        cx.notify();
    }

    pub fn open_externally(&mut self, cx: &mut Context<Self>) {
        let path = self
            .files
            .loaded
            .as_ref()
            .and_then(|loaded| loaded.right_path.as_ref().or(loaded.left_path.as_ref()))
            .cloned();
        self.app_menu_open = false;
        match path {
            Some(path) => match open_path(&path) {
                Ok(()) => {
                    self.status = Status::info(format!("Opened {}", path.display()));
                }
                Err(error) => self.status = Status::error(error),
            },
            None => self.status = Status::error("No file is open"),
        }
        cx.notify();
    }

    pub fn open_help(&mut self, cx: &mut Context<Self>) {
        self.app_menu_open = false;
        let url = "https://github.com/Abhishekrazy/cleave#readme";
        self.status = match open_path(Path::new(url)) {
            Ok(()) => Status::info("Opened the Cleave README"),
            Err(error) => Status::error(error),
        };
        cx.notify();
    }
}

fn absolute_path(path: &std::path::Path) -> String {
    if path.as_os_str().is_empty() {
        return String::new();
    }
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string()
}

fn close_doc_row(tag: &str, name: &str, theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_2()
        .rounded(px(5.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.))
                .rounded(px(3.))
                .bg(theme.accent)
                .text_color(theme.accent_text)
                .text_size(px(10.))
                .child("✓"),
        )
        .child(
            div()
                .text_size(px(11.5))
                .font_family(FONT_CODE)
                .text_color(theme.text)
                .child(format!("{tag}  {name}")),
        )
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme.warning)
                .child("unsaved"),
        )
}

fn menu_item<F>(
    id: &'static str,
    label: &'static str,
    shortcut: Option<&'static str>,
    checked: Option<bool>,
    theme: Theme,
    on_click: F,
) -> gpui::Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(25.))
        .px_2()
        .rounded(px(5.))
        .text_size(px(12.))
        .text_color(theme.text)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.accent_soft).text_color(theme.accent))
        .on_click(on_click)
        .child(
            div()
                .w(px(13.))
                .flex_shrink_0()
                .text_size(px(10.))
                .text_color(theme.accent)
                .child(if checked == Some(true) { "✓" } else { "" }),
        )
        .child(label);
    if let Some(shortcut) = shortcut {
        row = row.child(div().flex_1()).child(
            div()
                .flex_shrink_0()
                .text_size(px(10.))
                .font_family(FONT_CODE)
                .text_color(theme.text_faint)
                .child(shortcut),
        );
    }
    row
}

fn menu_section(label: &'static str, theme: Theme) -> Div {
    div()
        .px_2()
        .pt_2()
        .pb_1()
        .text_size(px(10.))
        .font_weight(Theme::ui_bold())
        .text_color(theme.text_faint)
        .child(label)
}

fn menu_separator(theme: Theme) -> Div {
    div().h(px(1.)).my_1().mx_1().bg(theme.border.opacity(0.7))
}

#[cfg(target_os = "windows")]
fn open_path(path: &Path) -> Result<(), String> {
    Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn open_path(path: &Path) -> Result<(), String> {
    Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_path(path: &Path) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}
