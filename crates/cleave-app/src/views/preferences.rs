// SPDX-License-Identifier: GPL-3.0-or-later

//! Preferences and the keyboard-shortcut reference.

use gpui::{Div, MouseButton, SharedString, Window, div, prelude::*, px};

use crate::app::{CleaveApp, Field, PrefsTab, Status};
use crate::settings::WhitespaceSetting;
use crate::theme::{FONT_CODE, Theme, ThemeMode};
use crate::ui::{ButtonKind, badge, button, key_hint, text_field};

macro_rules! any_rows {
    ($($element:expr),* $(,)?) => {
        vec![$($element.into_any_element()),*]
    };
    () => { Vec::new() };
}

impl CleaveApp {
    pub fn open_preferences(&mut self, cx: &mut Context<Self>) {
        self.prefs_open = true;
        self.shortcuts_open = false;
        self.app_menu_open = false;
        self.about_open = false;
        self.status_menu = None;
        cx.notify();
    }

    pub fn close_preferences(&mut self, cx: &mut Context<Self>) {
        self.prefs_open = false;
        cx.notify();
    }

    pub fn open_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.shortcuts_open = true;
        self.prefs_open = false;
        self.app_menu_open = false;
        self.about_open = false;
        self.status_menu = None;
        cx.notify();
    }

    pub fn close_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.shortcuts_open = false;
        cx.notify();
    }

    pub fn render_preferences(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let card = div()
            .id("prefs-card")
            .flex()
            .flex_col()
            .w(px(820.))
            .h(px(560.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(48.))
                    .px_4()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(Theme::ui_bold())
                                    .child("Preferences"),
                            )
                            .child(badge(
                                "saved automatically",
                                theme.text_faint,
                                theme.surface_raised,
                            )),
                    )
                    .child(
                        button(
                            "prefs-close",
                            "Close",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| this.close_preferences(cx)),
                        )
                        .h(px(26.)),
                    ),
            )
            .child(self.preferences_tabs(cx))
            .child(
                div()
                    .id("prefs-content")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .p_4()
                    .gap_3()
                    .children(self.preferences_content(cx)),
            );

        div()
            .id("prefs-overlay")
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
                cx.listener(|this, _, _, cx| this.close_preferences(cx)),
            )
            .child(card)
    }

    fn preferences_tabs(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut tabs = div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(46.))
            .px_3()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background);
        for tab in PrefsTab::ALL {
            let active = self.prefs_tab == tab;
            let mut item = div()
                .id(SharedString::from(format!("prefs-tab-{}", tab.label())))
                .flex()
                .items_center()
                .h(px(28.))
                .px_3()
                .rounded(px(6.))
                .text_size(px(11.5))
                .font_weight(Theme::ui_semibold())
                .cursor_pointer()
                .child(tab.label());
            item = if active {
                item.bg(theme.accent_soft).text_color(theme.accent)
            } else {
                item.text_color(theme.text_muted)
                    .hover(move |style| style.bg(theme.surface_raised).text_color(theme.text))
            };
            tabs = tabs.child(item.on_click(cx.listener(move |this, _, _, cx| {
                this.prefs_tab = tab;
                cx.notify();
            })));
        }
        tabs
    }

    fn preferences_content(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        match self.prefs_tab {
            PrefsTab::Editor => self.editor_preferences(cx),
            PrefsTab::Folders => self.folder_preferences(cx),
            PrefsTab::FileFilters => self.file_filter_preferences(cx),
            PrefsTab::TextFilters => self.text_filter_preferences(cx),
        }
    }

    fn editor_preferences(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let theme = self.theme;
        let settings = &self.settings.editor;
        let rows = any_rows![
            section("Appearance", theme),
            toggle_row(
                "pref-light-theme",
                "Light theme",
                self.settings.theme == ThemeMode::Light,
                theme,
                cx.listener(|this, _, _, cx| {
                    let next = if this.settings.theme == ThemeMode::Light {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    this.apply_theme(next, cx);
                }),
            ),
            section("Typography", theme),
            stepper_row(
                "Font size",
                format!("{:.1}", settings.font_size()),
                "font-size-minus",
                "font-size-plus",
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.font_size =
                        (this.settings.editor.font_size - 0.5).max(9.0);
                    this.save_settings();
                    cx.notify();
                }),
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.font_size =
                        (this.settings.editor.font_size + 0.5).min(22.0);
                    this.save_settings();
                    cx.notify();
                }),
            ),
            segmented_row(
                "Tab width",
                ["2", "4", "8"],
                settings.tab_width,
                &["tab-2", "tab-4", "tab-8"],
                theme,
                cx,
            ),
            section("Display", theme),
            toggle_row(
                "pref-line-numbers",
                "Show line numbers",
                settings.show_line_numbers,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.show_line_numbers =
                        !this.settings.editor.show_line_numbers;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            toggle_row(
                "pref-whitespace",
                "Show whitespace",
                settings.show_whitespace,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.show_whitespace = !this.settings.editor.show_whitespace;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            toggle_row(
                "pref-wrap",
                "Wrap long lines",
                settings.wrap_lines,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.wrap_lines = !this.settings.editor.wrap_lines;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            toggle_row(
                "pref-syntax",
                "Syntax highlighting",
                settings.syntax_highlighting,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.editor.syntax_highlighting =
                        !this.settings.editor.syntax_highlighting;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            note(
                "These preferences affect every comparison immediately and are stored in your user profile.",
                theme,
            ),
        ];

        rows
    }

    fn folder_preferences(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let theme = self.theme;
        let settings = &self.settings.folders;
        let rows = any_rows![
            section("Comparison", theme),
            toggle_row(
                "pref-shallow",
                "Compare by size and timestamp only",
                settings.shallow,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.folders.shallow = !this.settings.folders.shallow;
                    this.save_settings();
                    if this.folders.comparison.is_some() {
                        this.compare_folders();
                    }
                    cx.notify();
                }),
            ),
            toggle_row(
                "pref-symlinks",
                "Ignore symbolic links",
                settings.ignore_symlinks,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.folders.ignore_symlinks = !this.settings.folders.ignore_symlinks;
                    this.save_settings();
                    if this.folders.comparison.is_some() {
                        this.compare_folders();
                    }
                    cx.notify();
                }),
            ),
            section("Visible columns", theme),
            toggle_row(
                "pref-col-size",
                "Size",
                settings.show_size,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.folders.show_size = !this.settings.folders.show_size;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            toggle_row(
                "pref-col-modified",
                "Modification time",
                settings.show_modified,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.settings.folders.show_modified = !this.settings.folders.show_modified;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            note(
                "Folder filters are configured in the File Filters tab.",
                theme,
            ),
        ];

        rows
    }

    fn file_filter_preferences(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let theme = self.theme;
        let mut rows = any_rows![
            section("Filename filters", theme),
            note(
                "Names matching these patterns are skipped during folder comparisons. * matches any run of characters, ? matches one character.",
                theme,
            ),
        ];
        for (index, rule) in self.settings.folders.filters.iter().enumerate() {
            let active = rule.active;
            let pattern = rule.pattern.clone();
            let mut row = div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(32.))
                .px_2()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background);
            let check = div()
                .id(SharedString::from(format!("filter-toggle-{index}")))
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.))
                .rounded(px(3.))
                .border_1()
                .border_color(if active {
                    theme.accent
                } else {
                    theme.border_strong
                })
                .bg(if active { theme.accent } else { theme.surface })
                .text_color(theme.accent_text)
                .text_size(px(10.))
                .cursor_pointer()
                .child(if active { "✓" } else { "" })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(rule) = this.settings.folders.filters.get_mut(index) {
                        rule.active = !rule.active;
                    }
                    this.save_settings();
                    if this.folders.comparison.is_some() {
                        this.compare_folders();
                    }
                    cx.notify();
                }));
            row = row
                .child(check)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(11.5))
                        .font_family(FONT_CODE)
                        .text_color(theme.text)
                        .child(pattern),
                )
                .child(
                    button(
                        SharedString::from(format!("filter-remove-{index}")),
                        "×",
                        ButtonKind::Ghost,
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            if index < this.settings.folders.filters.len() {
                                this.settings.folders.filters.remove(index);
                            }
                            this.save_settings();
                            if this.folders.comparison.is_some() {
                                this.compare_folders();
                            }
                            cx.notify();
                        }),
                    )
                    .w(px(24.))
                    .h(px(24.))
                    .px_0(),
                );
            rows.push(row.into_any_element());
        }
        rows.push(
            div()
                .flex()
                .items_center()
                .gap_2()
                .mt_1()
                .child(self.filter_input(cx))
                .child(
                    button(
                        "filter-add",
                        "Add pattern",
                        ButtonKind::Primary,
                        theme,
                        cx.listener(|this, _, _, cx| this.add_filter(cx)),
                    )
                    .h(px(32.)),
                )
                .into_any_element(),
        );
        rows
    }

    fn filter_input(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let state = self.new_filter.clone();
        let focused = true;
        text_field(
            &state,
            theme,
            "new-filter",
            Some(SharedString::from("filter")),
            focused,
            Some(SharedString::from("*.log")),
        )
        .w(px(280.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.focus_field(Field::NewFilter, window);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event, window, cx| {
            this.handle_field_key(Field::NewFilter, event, window, cx);
        }))
    }

    fn text_filter_preferences(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let theme = self.theme;
        let current = self.settings.compare.whitespace;
        let mut rows = any_rows![
            section("Whitespace handling", theme),
            note(
                "Whitespace differences can be ignored for matching. The files themselves are never rewritten; arrows and saving still operate on the original text.",
                theme,
            ),
        ];
        for option in [
            WhitespaceSetting::Exact,
            WhitespaceSetting::IgnoreTrailing,
            WhitespaceSetting::IgnoreAll,
        ] {
            let active = current == option;
            rows.push(
                div()
                    .id(SharedString::from(format!("whitespace-{option:?}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(34.))
                    .px_2()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.compare.whitespace = option;
                        this.save_settings();
                        if this
                            .files
                            .loaded
                            .as_ref()
                            .is_some_and(|loaded| !loaded.dirty())
                            && !this.files.left.trimmed().is_empty()
                            && !this.files.right.trimmed().is_empty()
                        {
                            this.compare_files();
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(14.))
                            .rounded_full()
                            .border_1()
                            .border_color(if active {
                                theme.accent
                            } else {
                                theme.border_strong
                            })
                            .child(div().size(px(8.)).rounded_full().bg(if active {
                                theme.accent
                            } else {
                                theme.surface
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text)
                            .child(option.label()),
                    )
                    .into_any_element(),
            );
        }
        rows.push(
            note(
                "Custom regular-expression text filters are not part of this release.",
                theme,
            )
            .into_any_element(),
        );
        rows
    }
}

fn section(label: impl Into<SharedString>, theme: Theme) -> Div {
    div()
        .mt_1()
        .text_size(px(10.5))
        .font_weight(Theme::ui_bold())
        .text_color(theme.text_faint)
        .child(label.into())
}

fn note(text: impl Into<SharedString>, theme: Theme) -> Div {
    div()
        .text_size(px(10.5))
        .text_color(theme.text_faint)
        .child(text.into())
}

fn toggle_row<F>(
    id: &'static str,
    label: impl Into<SharedString>,
    value: bool,
    theme: Theme,
    on_click: F,
) -> gpui::Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_2()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(on_click)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.))
                .rounded(px(3.))
                .border_1()
                .border_color(if value {
                    theme.accent
                } else {
                    theme.border_strong
                })
                .bg(if value { theme.accent } else { theme.surface })
                .text_color(theme.accent_text)
                .text_size(px(10.))
                .child(if value { "✓" } else { "" }),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.text)
                .child(label.into()),
        )
}

fn stepper_row<F, G>(
    label: &str,
    value: String,
    minus_id: &'static str,
    plus_id: &'static str,
    theme: Theme,
    on_minus: F,
    on_plus: G,
) -> Div
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    G: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(160.))
                .text_size(px(12.))
                .text_color(theme.text)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .p(px(2.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(
                    button(minus_id, "−", ButtonKind::Ghost, theme, on_minus)
                        .w(px(26.))
                        .h(px(26.))
                        .px_0(),
                )
                .child(
                    div()
                        .w(px(40.))
                        .flex()
                        .justify_center()
                        .text_size(px(11.5))
                        .font_family(FONT_CODE)
                        .child(value),
                )
                .child(
                    button(plus_id, "+", ButtonKind::Ghost, theme, on_plus)
                        .w(px(26.))
                        .h(px(26.))
                        .px_0(),
                ),
        )
}

fn segmented_row(
    label: &str,
    choices: [&'static str; 3],
    current: usize,
    ids: &[&'static str; 3],
    theme: Theme,
    cx: &mut Context<CleaveApp>,
) -> Div {
    let mut row = div().flex().items_center().gap_2().child(
        div()
            .w(px(160.))
            .text_size(px(12.))
            .text_color(theme.text)
            .child(label.to_string()),
    );
    for (index, choice) in choices.iter().enumerate() {
        let value = [2usize, 4, 8][index];
        let active = current == value;
        let mut item = div()
            .id(ids[index])
            .flex()
            .items_center()
            .justify_center()
            .w(px(34.))
            .h(px(28.))
            .rounded(px(5.))
            .border_1()
            .border_color(if active { theme.accent } else { theme.border })
            .bg(if active {
                theme.accent_soft
            } else {
                theme.background
            })
            .text_size(px(11.5))
            .font_family(FONT_CODE)
            .text_color(if active {
                theme.accent
            } else {
                theme.text_muted
            })
            .cursor_pointer()
            .child(*choice);
        item = item.on_click(cx.listener(move |this, _, _, cx| {
            this.settings.editor.tab_width = value;
            this.save_settings();
            cx.notify();
        }));
        row = row.child(item);
    }
    row
}

impl CleaveApp {
    pub fn render_shortcuts(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let sections: &[(&str, &[(&str, &str)])] = &[
            (
                "General",
                &[
                    ("Ctrl+,", "Preferences"),
                    ("F1", "Keyboard shortcuts"),
                    ("Ctrl+F", "Find in diff"),
                    ("F5", "Refresh comparison"),
                    ("Ctrl+W", "Close comparison"),
                    ("Ctrl+Q", "Quit"),
                    ("Esc", "Close dialog / leave field"),
                ],
            ),
            (
                "Tabs",
                &[
                    ("F2…F4", "Folders / Git / GitHub"),
                    ("Ctrl+1…4", "Switch mode"),
                    ("Ctrl+Tab", "Next mode"),
                    ("Ctrl+Shift+Tab", "Previous mode"),
                ],
            ),
            (
                "Panes",
                &[
                    ("F7", "Next change"),
                    ("Shift+F7", "Previous change"),
                    ("Alt+↓", "Next change"),
                    ("Alt+↑", "Previous change"),
                ],
            ),
            (
                "File comparison",
                &[
                    ("Ctrl+S", "Save changed side"),
                    ("Alt+→", "Copy change to right"),
                    ("Alt+←", "Copy change to left"),
                    ("Ctrl+O", "Choose left file"),
                    ("Ctrl+Shift+O", "Choose right file"),
                ],
            ),
            (
                "Folder comparison",
                &[
                    ("Enter", "Compare after typing a path"),
                    ("F7", "Next change"),
                ],
            ),
            (
                "GitHub",
                &[
                    ("Ctrl+G", "Refresh pull requests"),
                    ("Ctrl+4", "Open GitHub tab"),
                ],
            ),
        ];

        let mut left_blocks: Vec<Div> = Vec::new();
        let mut right_blocks: Vec<Div> = Vec::new();
        for (index, (title, items)) in sections.iter().enumerate() {
            let mut block = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(Theme::ui_bold())
                        .text_color(theme.text_faint)
                        .child(*title),
                );
            for (keys, action) in items.iter() {
                block = block.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(170.))
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .child(key_hint(*keys, theme)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(11.5))
                                .text_color(theme.text_muted)
                                .child(*action),
                        ),
                );
            }
            if index % 2 == 0 {
                left_blocks.push(block);
            } else {
                right_blocks.push(block);
            }
        }

        let card = div()
            .id("shortcuts-card")
            .flex()
            .flex_col()
            .w(px(820.))
            .h(px(560.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(48.))
                    .px_4()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(Theme::ui_bold())
                            .child("Keyboard shortcuts"),
                    )
                    .child(
                        button(
                            "shortcuts-close",
                            "Close",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| this.close_shortcuts(cx)),
                        )
                        .h(px(26.)),
                    ),
            )
            .child(
                div()
                    .id("shortcuts-scroll")
                    .flex()
                    .items_start()
                    .gap_3()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .p_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .flex_1()
                            .min_w(px(0.))
                            .children(left_blocks),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .flex_1()
                            .min_w(px(0.))
                            .children(right_blocks),
                    ),
            );

        div()
            .id("shortcuts-overlay")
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
                cx.listener(|this, _, _, cx| this.close_shortcuts(cx)),
            )
            .child(card)
    }

    pub fn render_status_menu(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(menu) = self.status_menu else {
            return div();
        };
        let mut panel = div()
            .absolute()
            .bottom(px(62.))
            .right(px(12.))
            .w(px(230.))
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow_lg();
        match menu {
            crate::app::StatusMenu::Display => {
                panel = panel
                    .child(menu_label("Display", theme))
                    .child(status_toggle(
                        "status-line-numbers",
                        "Line numbers",
                        self.settings.editor.show_line_numbers,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.settings.editor.show_line_numbers =
                                !this.settings.editor.show_line_numbers;
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(status_toggle(
                        "status-whitespace",
                        "Show whitespace",
                        self.settings.editor.show_whitespace,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.settings.editor.show_whitespace =
                                !this.settings.editor.show_whitespace;
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(status_toggle(
                        "status-wrap",
                        "Wrap long lines",
                        self.settings.editor.wrap_lines,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.settings.editor.wrap_lines = !this.settings.editor.wrap_lines;
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(status_toggle(
                        "status-syntax",
                        "Syntax highlighting",
                        self.settings.editor.syntax_highlighting,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.settings.editor.syntax_highlighting =
                                !this.settings.editor.syntax_highlighting;
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(menu_link(
                        "status-preferences",
                        "More preferences…",
                        theme,
                        cx.listener(|this, _, _, cx| this.open_preferences(cx)),
                    ));
            }
            crate::app::StatusMenu::Encoding => {
                panel = panel.child(menu_label("Encoding", theme));
                let current = self
                    .files
                    .loaded
                    .as_ref()
                    .and_then(|loaded| loaded.left_info.as_ref())
                    .map(|info| info.encoding);
                for encoding in cleave_core::text::Encoding::ALL {
                    let active = current == Some(encoding);
                    let id = format!("encoding-{}", encoding.label().replace(' ', "-"));
                    panel = panel.child(
                        div()
                            .id(SharedString::from(id))
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(26.))
                            .px_2()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .text_size(px(11.5))
                            .text_color(if active { theme.accent } else { theme.text })
                            .hover(move |style| style.bg(theme.surface_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.reload_with_encoding(encoding, cx);
                            }))
                            .child(encoding.label())
                            .child(if active { "✓" } else { "" }),
                    );
                }
            }
            crate::app::StatusMenu::Syntax => {
                panel = panel.child(menu_label("Syntax", theme));
                let current = self.files.loaded.as_ref().map(|loaded| loaded.language);
                for language in cleave_core::syntax::Language::ALL {
                    let active = current == Some(language);
                    let id = format!("language-{}", language.label().replace(' ', "-"));
                    panel = panel.child(
                        div()
                            .id(SharedString::from(id))
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(26.))
                            .px_2()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .text_size(px(11.5))
                            .text_color(if active { theme.accent } else { theme.text })
                            .hover(move |style| style.bg(theme.surface_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_language(language, cx);
                            }))
                            .child(language.label())
                            .child(if active { "✓" } else { "" }),
                    );
                }
            }
            crate::app::StatusMenu::Goto => {
                panel = panel
                    .child(menu_label("Go to line", theme))
                    .child(self.goto_input(cx))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.text_faint)
                            .child("Press Enter to jump"),
                    );
            }
        }
        panel
    }

    fn goto_input(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = self.theme;
        let state = self.goto_line.clone();
        text_field(
            &state,
            theme,
            "goto-line",
            None,
            true,
            Some(SharedString::from("Line number")),
        )
        .w_full()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.focus_field(Field::GotoLine, window);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event, window, cx| {
            this.handle_field_key(Field::GotoLine, event, window, cx);
        }))
    }

    /// Re-open both sides using a forced encoding.
    pub fn reload_with_encoding(
        &mut self,
        encoding: cleave_core::text::Encoding,
        cx: &mut Context<Self>,
    ) {
        let Some(loaded) = self.files.loaded.as_ref() else {
            return;
        };
        if !loaded.editable {
            self.status = Status::error("This comparison is read-only");
            self.status_menu = None;
            cx.notify();
            return;
        }
        if loaded.dirty() {
            self.status = Status::error("Save your changes before changing the encoding");
            self.status_menu = None;
            cx.notify();
            return;
        }
        let (Some(left_path), Some(right_path)) =
            (loaded.left_path.clone(), loaded.right_path.clone())
        else {
            self.status = Status::error("This comparison has no files on disk");
            self.status_menu = None;
            cx.notify();
            return;
        };
        let left = cleave_core::text::read_text_as(&left_path, encoding);
        let right = cleave_core::text::read_text_as(&right_path, encoding);
        let (Ok(left), Ok(right)) = (left, right) else {
            self.status = Status::error("Could not read files with that encoding");
            cx.notify();
            return;
        };
        let labels = (loaded.left_label.clone(), loaded.right_label.clone());
        let path_hint = left_path.clone();
        match crate::views::files::load_texts_with_mode(
            &left.text,
            &right.text,
            &labels.0,
            &labels.1,
            &path_hint,
            self.settings.compare.whitespace.to_mode(),
        ) {
            Ok(mut rebuilt) => {
                rebuilt.left_path = Some(left_path);
                rebuilt.right_path = Some(right_path);
                rebuilt.left_info = Some(left);
                rebuilt.right_info = Some(right);
                rebuilt.editable = true;
                rebuilt.language = self
                    .files
                    .loaded
                    .as_ref()
                    .map(|loaded| loaded.language)
                    .unwrap_or(rebuilt.language);
                rebuilt.rebuild_highlighting();
                self.files.loaded = Some(rebuilt);
                self.status = Status::success(format!("Encoding set to {}", encoding.label()));
                self.files.current_hunk = 0;
                self.status_menu = None;
            }
            Err(error) => {
                self.status = Status::error(error);
            }
        }
        cx.notify();
    }

    pub fn set_language(
        &mut self,
        language: cleave_core::syntax::Language,
        cx: &mut Context<Self>,
    ) {
        if let Some(loaded) = self.files.loaded.as_mut() {
            loaded.language = language;
            loaded.rebuild_highlighting();
            self.status = Status::success(format!("Syntax set to {}", language.label()));
            self.status_menu = None;
        }
        cx.notify();
    }
}

fn menu_label(label: &str, theme: Theme) -> Div {
    div()
        .px_2()
        .pt_1()
        .pb_1()
        .text_size(px(10.))
        .font_weight(Theme::ui_bold())
        .text_color(theme.text_faint)
        .child(label.to_string())
}

fn status_toggle<F>(
    id: &'static str,
    label: &'static str,
    value: bool,
    theme: Theme,
    on_click: F,
) -> gpui::Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_between()
        .h(px(26.))
        .px_2()
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(theme.text)
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(on_click)
        .child(label)
        .child(if value { "✓" } else { "" })
}

fn menu_link<F>(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    on_click: F,
) -> gpui::Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .h(px(26.))
        .px_2()
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(theme.accent)
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(on_click)
        .child(label)
}
