// SPDX-License-Identifier: GPL-3.0-or-later

//! The Folders tab: compare two directory trees.

use std::path::PathBuf;

use gpui::{Div, MouseButton, SharedString, Window, div, prelude::*, px, uniform_list};

use cleave_core::filesystem::{DirComparison, DirEntryDiff, EntryStatus};

use crate::app::{CleaveApp, Field};
use crate::theme::{FONT_CODE, FONT_UI, Theme};
use crate::ui::{ButtonKind, badge, button, text_field};

const ROW_HEIGHT: f32 = 31.0;

impl CleaveApp {
    pub fn render_folders(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.folders_toolbar(window, cx))
            .child(self.folders_body(cx))
            .when_some(self.folders.comparison.as_ref(), |this, comparison| {
                this.child(self.folders_footer(comparison))
            })
            .when_some(self.folders.error.clone(), |this, error| {
                this.child(
                    div()
                        .px_4()
                        .py_2()
                        .bg(theme.delete_bg)
                        .text_color(theme.danger)
                        .text_size(px(11.5))
                        .child(error),
                )
            })
    }

    fn folders_toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let left = {
            let state = self.folders.left.clone();
            let focused = state.focus.is_focused(window);
            text_field(
                &state,
                theme,
                "folder-left",
                Some(SharedString::from("A")),
                focused,
                None,
            )
            .flex_1()
            .min_w(px(0.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.focus_field(Field::FolderLeft, window);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event, window, cx| {
                this.handle_field_key(Field::FolderLeft, event, window, cx);
            }))
        };
        let right = {
            let state = self.folders.right.clone();
            let focused = state.focus.is_focused(window);
            text_field(
                &state,
                theme,
                "folder-right",
                Some(SharedString::from("B")),
                focused,
                None,
            )
            .flex_1()
            .min_w(px(0.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.focus_field(Field::FolderRight, window);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event, window, cx| {
                this.handle_field_key(Field::FolderRight, event, window, cx);
            }))
        };

        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(58.))
            .px_4()
            .border_b_1()
            .border_color(theme.border)
            .child(left)
            .child(
                button(
                    "pick-folder-left",
                    "…",
                    ButtonKind::Secondary,
                    theme,
                    cx.listener(|this, _, _, cx| this.pick_folder(Field::FolderLeft, cx)),
                )
                .w(px(34.))
                .px_0(),
            )
            .child(
                button(
                    "swap-folders",
                    "⇄",
                    ButtonKind::Ghost,
                    theme,
                    cx.listener(|this, _, _, cx| {
                        let left = this.folders.left.value.clone();
                        let right = this.folders.right.value.clone();
                        this.folders.left.set(right);
                        this.folders.right.set(left);
                        if this.folders.comparison.is_some() {
                            this.compare_folders();
                        }
                        cx.notify();
                    }),
                )
                .w(px(34.))
                .px_0(),
            )
            .child(right)
            .child(
                button(
                    "pick-folder-right",
                    "…",
                    ButtonKind::Secondary,
                    theme,
                    cx.listener(|this, _, _, cx| this.pick_folder(Field::FolderRight, cx)),
                )
                .w(px(34.))
                .px_0(),
            )
            .child(
                button(
                    "compare-folders",
                    "Compare",
                    ButtonKind::Primary,
                    theme,
                    cx.listener(|this, _, _, cx| {
                        this.compare_folders();
                        cx.notify();
                    }),
                )
                .px_4(),
            )
    }

    fn folders_body(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(comparison) = self.folders.comparison.as_ref() else {
            return self.folders_empty_state(cx);
        };
        let filtered =
            comparison.filtered(self.folders.filter.trimmed(), self.folders.only_differences);
        let rows = filtered.len();
        let entries: Vec<DirEntryDiff> = filtered.into_iter().cloned().collect();
        let left_root = comparison.left_root.clone();
        let right_root = comparison.right_root.clone();
        let weak = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(46.))
                    .px_3()
                    .bg(theme.surface)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(badge(
                        format!("{} same", comparison.stats.same),
                        theme.text_muted,
                        theme.surface_raised,
                    ))
                    .child(badge(
                        format!("{} modified", comparison.stats.modified),
                        theme.warning,
                        theme.modify_bg,
                    ))
                    .child(badge(
                        format!("{} left only", comparison.stats.left_only),
                        theme.danger,
                        theme.delete_bg,
                    ))
                    .child(badge(
                        format!("{} right only", comparison.stats.right_only),
                        theme.success,
                        theme.add_bg,
                    ))
                    .child(div().flex_1())
                    .child(
                        button(
                            "toggle-only-diffs",
                            if self.folders.only_differences {
                                "Showing differences"
                            } else {
                                "Showing all files"
                            },
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.folders.only_differences = !this.folders.only_differences;
                                cx.notify();
                            }),
                        )
                        .h(px(26.)),
                    )
                    .child({
                        let state = self.folders.filter.clone();
                        text_field(
                            &state,
                            theme,
                            "folder-filter",
                            None,
                            false,
                            Some(SharedString::from("Filter paths…")),
                        )
                        .w(px(230.))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.focus_field(Field::FolderFilter, window);
                                cx.notify();
                            }),
                        )
                        .on_key_down(cx.listener(
                            |this, event, window, cx| {
                                this.handle_field_key(Field::FolderFilter, event, window, cx);
                            },
                        ))
                    }),
            )
            .child(
                div().flex_1().min_h(px(0.)).child(
                    uniform_list(
                        "folder-entries",
                        rows,
                        cx.processor(move |this, range: std::ops::Range<usize>, _window, _app| {
                            let theme = this.theme;
                            let show_size = this.settings.folders.show_size;
                            let show_modified = this.settings.folders.show_modified;
                            range
                                .filter_map(|index| {
                                    let entry = entries.get(index)?;
                                    Some(folder_row(
                                        entry,
                                        theme,
                                        left_root.clone(),
                                        right_root.clone(),
                                        weak.clone(),
                                        show_size,
                                        show_modified,
                                    ))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .h_full(),
                ),
            )
    }

    fn folders_footer(&self, comparison: &DirComparison) -> Div {
        let theme = self.theme;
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
                    .text_size(px(10.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.text_faint)
                    .child(format!(
                        "{} entries · {}",
                        comparison.stats.total,
                        if comparison.errors.is_empty() {
                            "no errors".to_string()
                        } else {
                            format!("{} errors", comparison.errors.len())
                        }
                    )),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_faint)
                    .child("Click a file to open it side by side"),
            )
    }

    fn folders_empty_state(&self, cx: &mut Context<Self>) -> Div {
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
                    .w(px(460.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(Theme::ui_bold())
                            .child("Compare whole trees"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .text_align(gpui::TextAlign::Center)
                            .child("Cleave walks both folders, hashes the files, and lists what was added, removed or changed. Ignored by default: .git, target and node_modules."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(button(
                                "folders-pick-left",
                                "Choose left folder",
                                ButtonKind::Primary,
                                theme,
                                cx.listener(|this, _, _, cx| this.pick_folder(Field::FolderLeft, cx)),
                            ))
                            .child(button(
                                "folders-pick-right",
                                "Choose right folder",
                                ButtonKind::Secondary,
                                theme,
                                cx.listener(|this, _, _, cx| this.pick_folder(Field::FolderRight, cx)),
                            )),
                    ),
            )
    }
}

fn folder_row(
    entry: &DirEntryDiff,
    theme: Theme,
    left_root: PathBuf,
    right_root: PathBuf,
    weak: gpui::WeakEntity<CleaveApp>,
    show_size: bool,
    show_modified: bool,
) -> gpui::Stateful<Div> {
    let (fg, bg, label) = match entry.status {
        EntryStatus::Same => (theme.text_faint, theme.surface_raised, "="),
        EntryStatus::Modified => (theme.warning, theme.modify_bg, "M"),
        EntryStatus::LeftOnly => (theme.danger, theme.delete_bg, "L"),
        EntryStatus::RightOnly => (theme.success, theme.add_bg, "R"),
        EntryStatus::TypeChanged => (theme.info, theme.selection, "T"),
        EntryStatus::Error => (theme.danger, theme.delete_bg, "!"),
    };
    let size = entry
        .right
        .as_ref()
        .or(entry.left.as_ref())
        .map(|info| info.size_label())
        .unwrap_or_default();
    let modified = entry
        .right
        .as_ref()
        .or(entry.left.as_ref())
        .and_then(|info| info.modified)
        .map(format_modified)
        .unwrap_or_default();
    let display = entry.display.clone();
    let (parent, name) = match display.rsplit_once('/') {
        Some((parent, name)) => (format!("{parent}/"), name.to_string()),
        None => (String::new(), display.clone()),
    };
    let rel = entry.rel.clone();
    let has_left = entry.left.is_some();
    let has_right = entry.right.is_some();

    div()
        .id(SharedString::from(format!("folder-{}", entry.display)))
        .flex()
        .items_center()
        .gap_2()
        .h(px(ROW_HEIGHT))
        .px_3()
        .border_b_1()
        .border_color(theme.border.opacity(0.35))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(move |_, _, app| {
            let left = has_left
                .then(|| left_root.join(&rel))
                .filter(|path| path.exists());
            let right = has_right
                .then(|| right_root.join(&rel))
                .filter(|path| path.exists());
            weak.update(app, |this, cx| {
                this.open_paths_diff(left, right, cx);
            })
            .ok();
        })
        .child(badge(label, fg, bg))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_family(FONT_CODE)
                        .text_color(theme.text_faint)
                        .whitespace_nowrap()
                        .child(parent),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_family(FONT_UI)
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(name),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .when(show_size, |this| {
                    this.child(
                        div()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_faint)
                            .child(size),
                    )
                })
                .when(show_modified, |this| {
                    this.child(
                        div()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_faint)
                            .child(modified),
                    )
                }),
        )
}

fn format_modified(time: std::time::SystemTime) -> String {
    let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    let Ok(then) = time.duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    let seconds = now.as_secs().saturating_sub(then.as_secs());
    if seconds < 60 {
        "just now".to_string()
    } else if seconds < 3600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3600)
    } else if seconds < 86_400 * 365 {
        format!("{}d ago", seconds / 86_400)
    } else {
        format!("{}y ago", seconds / (86_400 * 365))
    }
}
