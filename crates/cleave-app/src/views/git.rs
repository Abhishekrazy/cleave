// SPDX-License-Identifier: GPL-3.0-or-later

//! The Git tab: working tree status and recent history for the open repo.

use gpui::{Div, MouseButton, SharedString, Window, div, prelude::*, px, uniform_list};

use cleave_core::git::GitStatusEntry;

use crate::app::{CleaveApp, Field};
use crate::theme::{FONT_CODE, Theme};
use crate::ui::{ButtonKind, badge, button, text_field};

const ROW: f32 = 32.0;

impl CleaveApp {
    pub fn render_git(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.git_toolbar(window, cx))
            .child(self.git_body(cx))
            .when_some(self.git.error.clone(), |this, error| {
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

    fn git_toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let state = self.git.path.clone();
        let focused = state.focus.is_focused(window);
        let path_field = text_field(
            &state,
            theme,
            "git-path",
            Some(SharedString::from("repo")),
            focused,
            None,
        )
        .flex_1()
        .min_w(px(0.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.focus_field(Field::GitPath, window);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event, window, cx| {
            this.handle_field_key(Field::GitPath, event, window, cx);
        }));

        let repo_meta = self.git.loaded.as_ref().map(|repo| {
            let branch = repo
                .branch
                .clone()
                .unwrap_or_else(|| "detached".to_string());
            let upstream = repo.upstream.clone().unwrap_or_default();
            (branch, upstream, repo.ahead, repo.behind, repo.head.clone())
        });

        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(58.))
            .px_4()
            .border_b_1()
            .border_color(theme.border)
            .child(path_field)
            .child(
                button(
                    "git-browse",
                    "…",
                    ButtonKind::Secondary,
                    theme,
                    cx.listener(|this, _, _, cx| this.pick_folder(Field::GitPath, cx)),
                )
                .w(px(34.))
                .px_0(),
            )
            .child(button(
                "git-open",
                "Open",
                ButtonKind::Primary,
                theme,
                cx.listener(|this, _, window, cx| this.open_repo_from_field(window, cx)),
            ))
            .child(button(
                "git-refresh",
                "Refresh",
                ButtonKind::Ghost,
                theme,
                cx.listener(|this, _, _, cx| this.reload_repo(cx)),
            ))
            .child(div().flex().items_center().gap_2().when_some(
                repo_meta,
                |this, (branch, upstream, ahead, behind, head)| {
                    this.child(badge(branch, theme.text, theme.surface_raised))
                        .when(!upstream.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_size(px(10.5))
                                    .font_family(FONT_CODE)
                                    .text_color(theme.text_faint)
                                    .child(format!("→ {upstream}")),
                            )
                        })
                        .when(ahead > 0, |this| {
                            this.child(badge(format!("↑{ahead}"), theme.success, theme.add_bg))
                        })
                        .when(behind > 0, |this| {
                            this.child(badge(format!("↓{behind}"), theme.warning, theme.modify_bg))
                        })
                        .when_some(head, |this, head| {
                            this.child(
                                div()
                                    .text_size(px(10.5))
                                    .font_family(FONT_CODE)
                                    .text_color(theme.text_faint)
                                    .child(head),
                            )
                        })
                },
            ))
            .child(div().flex_1())
            .child(button(
                "git-prs",
                "Pull requests",
                ButtonKind::Secondary,
                theme,
                cx.listener(|this, _, _, cx| this.open_github(cx)),
            ))
    }

    fn git_body(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(repo) = self.git.loaded.as_ref() else {
            return self.git_empty_state(cx);
        };
        let entries = repo.entries.clone();
        let entries_empty = entries.is_empty();
        let commits = repo.commits.clone();
        let weak = cx.entity().downgrade();
        let weak_log = weak.clone();
        let slug = repo.slug.clone();
        let remote = repo.remote.clone();
        let root = repo.root.clone();

        let status_panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(44.))
                    .px_3()
                    .bg(theme.surface)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(Theme::ui_bold())
                                    .text_color(theme.text)
                                    .child("Working tree"),
                            )
                            .child(badge(
                                format!("{}", entries.len()),
                                theme.text_muted,
                                theme.surface_raised,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("Click a file to diff it against HEAD"),
                    ),
            )
            .child(
                div().flex_1().min_h(px(0.)).child(
                    uniform_list(
                        "git-status",
                        entries.len(),
                        cx.processor(move |this, range: std::ops::Range<usize>, _window, _app| {
                            let theme = this.theme;
                            range
                                .filter_map(|index| {
                                    let entry = entries.get(index)?;
                                    Some(status_row(entry, index, theme, weak.clone()))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .h_full(),
                ),
            )
            .when(entries_empty, |this| {
                this.child(
                    div()
                        .p_4()
                        .text_size(px(11.5))
                        .text_color(theme.text_faint)
                        .child("Working tree clean."),
                )
            });

        let log_panel = div()
            .flex()
            .flex_col()
            .w(px(430.))
            .min_w(px(340.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(44.))
                    .px_3()
                    .bg(theme.surface)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(Theme::ui_bold())
                            .child("Recent commits"),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_faint)
                            .child(root.display().to_string()),
                    ),
            )
            .child(
                div().flex_1().min_h(px(0.)).child(
                    uniform_list(
                        "git-log",
                        commits.len(),
                        cx.processor(move |this, range: std::ops::Range<usize>, _window, _app| {
                            let theme = this.theme;
                            range
                                .filter_map(|index| {
                                    let commit = commits.get(index)?;
                                    Some(commit_row(commit, index, theme, weak_log.clone()))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .h_full(),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .border_t_1()
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(Theme::ui_bold())
                            .text_color(theme.text_faint)
                            .child("GITHUB"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family(FONT_CODE)
                            .text_color(if slug.is_some() {
                                theme.success
                            } else {
                                theme.text_faint
                            })
                            .child(
                                slug.as_ref()
                                    .map(|slug| slug.to_string())
                                    .or(remote)
                                    .unwrap_or_else(|| "no GitHub remote".to_string()),
                            ),
                    ),
            );

        div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .child(status_panel)
            .child(log_panel)
    }

    fn git_empty_state(&self, cx: &mut Context<Self>) -> Div {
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
                            .child("Point Cleave at a repository"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .text_align(gpui::TextAlign::Center)
                            .child("The Git tab reads status, branches and recent commits, and opens any changed file against HEAD. Everything runs through the system git executable."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(button(
                                "git-open-here",
                                "Open current folder",
                                ButtonKind::Primary,
                                theme,
                                cx.listener(|this, _, window, cx| {
                                    let cwd = std::env::current_dir().unwrap_or_default();
                                    this.git.path.set(cwd.to_string_lossy().to_string());
                                    this.open_repo_from_field(window, cx);
                                }),
                            ))
                            .child(button(
                                "git-browse-empty",
                                "Browse…",
                                ButtonKind::Secondary,
                                theme,
                                cx.listener(|this, _, _, cx| this.pick_folder(Field::GitPath, cx)),
                            )),
                    ),
            )
    }
}

fn status_row(
    entry: &GitStatusEntry,
    index: usize,
    theme: Theme,
    weak: gpui::WeakEntity<CleaveApp>,
) -> gpui::Stateful<Div> {
    let (fg, bg) = if entry.is_conflicted() {
        (theme.danger, theme.delete_bg)
    } else if entry.is_untracked() {
        (theme.info, theme.selection)
    } else if entry.index == 'A' {
        (theme.success, theme.add_bg)
    } else if entry.index == 'D' || entry.worktree == 'D' {
        (theme.danger, theme.delete_bg)
    } else {
        (theme.warning, theme.modify_bg)
    };
    let code = entry.short_code().trim().to_string();
    let path = entry.path.to_string_lossy().to_string();
    let (parent, name) = match path.rsplit_once(['/', '\\']) {
        Some((parent, name)) => (format!("{}/", parent.replace('\\', "/")), name.to_string()),
        None => (String::new(), path.clone()),
    };
    let label = entry.label().to_string();
    div()
        .id(SharedString::from(format!("git-status-{index}")))
        .flex()
        .items_center()
        .gap_2()
        .h(px(ROW))
        .px_3()
        .border_b_1()
        .border_color(theme.border.opacity(0.35))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(move |_, _, app| {
            weak.update(app, |this, cx| {
                this.open_git_entry(index, cx);
                cx.notify();
            })
            .ok();
        })
        .child(badge(code, fg, bg))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_family(FONT_CODE)
                        .text_color(theme.text_faint)
                        .whitespace_nowrap()
                        .child(parent),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(name),
                ),
        )
        .child(div().text_size(px(10.)).text_color(fg).child(label))
}

fn commit_row(
    commit: &cleave_core::git::GitCommit,
    index: usize,
    theme: Theme,
    weak: gpui::WeakEntity<CleaveApp>,
) -> gpui::Stateful<Div> {
    let id = commit.short_id.clone();
    div()
        .id(SharedString::from(format!("commit-{}", commit.id)))
        .flex()
        .items_center()
        .gap_2()
        .h(px(44.))
        .px_3()
        .border_b_1()
        .border_color(theme.border.opacity(0.3))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover))
        .on_click(move |_, _, app| {
            weak.update(app, |this, cx| {
                this.open_commit(index, cx);
                cx.notify();
            })
            .ok();
        })
        .child(
            div()
                .text_size(px(10.))
                .font_family(FONT_CODE)
                .text_color(theme.accent)
                .child(id),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(commit.subject.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(px(10.))
                        .text_color(theme.text_faint)
                        .child(commit.author.clone())
                        .child("·")
                        .child(format_timestamp(commit.timestamp)),
                ),
        )
}

fn format_timestamp(timestamp: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let seconds = (now - timestamp).max(0);
    if seconds < 60 {
        "just now".to_string()
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h", seconds / 3600)
    } else {
        format!("{}d", seconds / 86_400)
    }
}
