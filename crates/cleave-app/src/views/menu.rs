// SPDX-License-Identifier: GPL-3.0-or-later

//! The application menu and About window.

use std::path::Path;
use std::process::Command;

use gpui::{Div, MouseButton, Window, div, prelude::*, px};

use crate::app::{CleaveApp, Mode, Status};
use crate::theme::{FONT_CODE, Theme};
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
            .bg(gpui::black().opacity(0.45))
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
        .h(px(27.))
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
