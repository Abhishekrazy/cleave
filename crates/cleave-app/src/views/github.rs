// SPDX-License-Identifier: GPL-3.0-or-later

//! The GitHub tab: pull requests, changed files and CI checks.

use std::path::Path;

use gpui::{Div, MouseButton, SharedString, Window, div, prelude::*, px, uniform_list};

use cleave_core::github::{CheckState, ChecksReport, PullFile, PullRequest};
use cleave_core::patch::{PatchLineKind, parse_patch};

use crate::app::{CleaveApp, Field, Mode};
use crate::theme::{FONT_CODE, Theme};
use crate::ui::{ButtonKind, badge, button, text_field};

impl CleaveApp {
    pub fn render_github(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut root = div().flex().flex_col().size_full();
        root = root.child(self.github_toolbar(window, cx));
        if self.github.user.is_none() {
            root = root.child(self.github_connect_panel(cx));
        } else if self.github.repo.is_none() {
            root = root.child(self.github_repo_panel(cx));
        } else {
            root = root.child(self.github_workspace(cx));
        }
        if let Some(error) = self.github.error.clone() {
            root = root.child(
                div()
                    .px_4()
                    .py_2()
                    .bg(theme.delete_bg)
                    .text_color(theme.danger)
                    .text_size(px(11.5))
                    .child(error),
            );
        }
        root
    }

    fn github_toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let connected = self.github.user.is_some();
        let filter = self.github.filter.clone();
        let focused = filter.focus.is_focused(window);
        let filter_field = text_field(
            &filter,
            theme,
            "github-filter",
            None,
            focused,
            Some(SharedString::from("Filter pull requests…")),
        )
        .w(px(260.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.focus_field(Field::GithubFilter, window);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event, window, cx| {
            this.handle_field_key(Field::GithubFilter, event, window, cx);
        }));

        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(58.))
            .px_4()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(badge("GitHub", theme.text, theme.surface_raised))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_muted)
                            .child(
                                self.github
                                    .repo
                                    .as_ref()
                                    .map(|repo| repo.to_string())
                                    .unwrap_or_else(|| "no repository".to_string()),
                            ),
                    ),
            )
            .when(connected, |this| this.child(filter_field))
            .child(div().flex_1())
            .when_some(self.github.user.as_ref(), |this, user| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(div().size(px(6.)).rounded_full().bg(theme.success))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(theme.text_muted)
                                        .child(user.login.clone()),
                                ),
                        )
                        .child(button(
                            "github-refresh",
                            "Refresh",
                            ButtonKind::Secondary,
                            theme,
                            cx.listener(|this, _, _, cx| this.refresh_pulls(cx)),
                        )),
                )
            })
            .when(!connected, |this| {
                this.child(button(
                    "github-connect",
                    if self.github.loading {
                        "Connecting…"
                    } else {
                        "Connect GitHub"
                    },
                    ButtonKind::Primary,
                    theme,
                    cx.listener(|this, _, _, cx| this.connect_github(cx)),
                ))
            })
    }

    fn github_connect_panel(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let error = self
            .github
            .token_error
            .clone()
            .unwrap_or_else(|| "No token detected yet".to_string());
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w(px(620.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(Theme::ui_bold())
                            .child("Bring pull requests into the diff"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .child("Cleave talks to the GitHub REST API with a token. It reuses the GitHub CLI when you are signed in, so `gh auth login` is usually the only step."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_3()
                            .rounded(px(8.))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.border)
                            .child(code_hint("gh auth login", theme))
                            .child(code_hint("set GITHUB_TOKEN=github_pat_…", theme))
                            .child(code_hint("echo <token> > %USERPROFILE%\\.cleave\\token", theme)),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.danger)
                            .child(error),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(button(
                                "github-retry",
                                "Retry connection",
                                ButtonKind::Primary,
                                theme,
                                cx.listener(|this, _, _, cx| this.connect_github(cx)),
                            ))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .child("The token never leaves this process."),
                            ),
                    ),
            )
    }

    fn github_repo_panel(&self, cx: &mut Context<Self>) -> Div {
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
                            .child("No GitHub repository found"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .text_align(gpui::TextAlign::Center)
                            .child("Open a repository with a GitHub origin in the Git tab. Cleave reads the origin URL and lists its open pull requests."),
                    )
                    .child(button(
                        "github-goto-git",
                        "Open the Git tab",
                        ButtonKind::Primary,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.mode = Mode::Git;
                            cx.notify();
                        }),
                    )),
            )
    }

    fn github_workspace(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let needle = self.github.filter.trimmed().to_lowercase();
        let pulls: Vec<(usize, PullRequest)> = self
            .github
            .pulls
            .iter()
            .enumerate()
            .filter(|(_, pr)| {
                needle.is_empty()
                    || pr.title.to_lowercase().contains(&needle)
                    || pr.user.login.to_lowercase().contains(&needle)
                    || pr.number.to_string().contains(&needle)
                    || pr.head.git_ref.to_lowercase().contains(&needle)
            })
            .map(|(index, pr)| (index, pr.clone()))
            .collect();
        let weak = cx.entity().downgrade();
        let selected = self.github.selected;
        let pull_count = self.github.pulls.len();

        let list = div()
            .flex()
            .flex_col()
            .w(px(350.))
            .min_w(px(280.))
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(42.))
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
                                    .child("Open pull requests"),
                            )
                            .child(badge(
                                pull_count.to_string(),
                                theme.text_muted,
                                theme.surface_raised,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child(if self.github.loading {
                                "loading…"
                            } else {
                                ""
                            }),
                    ),
            )
            .child(
                div().flex_1().min_h(px(0.)).child(
                    uniform_list(
                        "github-pulls",
                        pulls.len(),
                        cx.processor(move |this, range: std::ops::Range<usize>, _window, _app| {
                            let theme = this.theme;
                            range
                                .filter_map(|index| {
                                    let (real, pr) = pulls.get(index)?;
                                    Some(pull_row(
                                        pr,
                                        *real,
                                        selected == Some(*real),
                                        theme,
                                        weak.clone(),
                                    ))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .h_full(),
                ),
            );

        let detail = self.github_detail_panel(cx);
        div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .child(list)
            .child(detail)
    }

    fn github_detail_panel(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(detail) = self.github.detail.as_ref() else {
            return div().flex_1().flex().items_center().justify_center().child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(Theme::ui_bold())
                            .child("Select a pull request"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child("Files, checks and the patch appear here."),
                    ),
            );
        };
        let pr = &detail.pr;
        let weak = cx.entity().downgrade();
        let files = detail.files.clone();
        let selected_file = detail.selected_file;
        let checks = detail.checks.clone();

        let middle = div()
            .flex()
            .flex_col()
            .w(px(390.))
            .min_w(px(310.))
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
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
                                    .text_size(px(10.5))
                                    .font_family(FONT_CODE)
                                    .text_color(theme.accent)
                                    .child(format!("#{}", pr.number)),
                            )
                            .child(badge(
                                if pr.draft {
                                    "draft".to_string()
                                } else {
                                    pr.state.clone()
                                },
                                if pr.draft {
                                    theme.text_muted
                                } else {
                                    theme.success
                                },
                                if pr.draft {
                                    theme.surface_raised
                                } else {
                                    theme.add_bg
                                },
                            ))
                            .when(pr.merged, |this| {
                                this.child(badge("merged", theme.info, theme.selection))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(Theme::ui_bold())
                            .text_color(theme.text)
                            .child(pr.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(10.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text_muted)
                            .child(pr.user.login.clone())
                            .child("·")
                            .child(pr.head.git_ref.clone())
                            .child("→")
                            .child(pr.base.git_ref.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(badge(
                                format!(
                                    "+{}",
                                    pr.additions.unwrap_or_else(|| {
                                        detail.files.iter().map(|file| file.additions).sum()
                                    })
                                ),
                                theme.success,
                                theme.add_bg,
                            ))
                            .child(badge(
                                format!(
                                    "−{}",
                                    pr.deletions.unwrap_or_else(|| {
                                        detail.files.iter().map(|file| file.deletions).sum()
                                    })
                                ),
                                theme.danger,
                                theme.delete_bg,
                            ))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .child(format!(
                                        "{} files{}",
                                        pr.changed_files.unwrap_or(detail.files.len() as u64),
                                        pr.commits
                                            .map(|commits| format!(" · {commits} commits"))
                                            .unwrap_or_default()
                                    )),
                            ),
                    ),
            )
            .child(checks_panel(checks.as_ref(), theme))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(34.))
                    .px_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(Theme::ui_bold())
                            .text_color(theme.text_muted)
                            .child(format!("Files ({})", files.len())),
                    )
                    .child(div().text_size(px(10.)).text_color(theme.text_faint).child(
                        if self.github.detail_loading {
                            "loading…"
                        } else {
                            ""
                        },
                    )),
            )
            .child(
                div().flex_1().min_h(px(0.)).child(
                    uniform_list(
                        "github-files",
                        files.len(),
                        cx.processor(move |this, range: std::ops::Range<usize>, _window, _app| {
                            let theme = this.theme;
                            range
                                .filter_map(|index| {
                                    let file = files.get(index)?;
                                    Some(file_row(
                                        file,
                                        index,
                                        selected_file == Some(index),
                                        theme,
                                        weak.clone(),
                                    ))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .h_full(),
                ),
            );

        let right = self.patch_panel(cx);
        div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .child(middle)
            .child(right)
    }

    fn patch_panel(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(detail) = self.github.detail.as_ref() else {
            return div().flex_1();
        };
        let Some(file) = detail
            .selected_file
            .and_then(|index| detail.files.get(index))
        else {
            return div().flex_1().flex().items_center().justify_center().child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child("Select a file to inspect its patch"),
            );
        };
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .h(px(42.))
            .px_3()
            .bg(theme.surface)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.))
                    .child(file_status_badge(&file.status, theme))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_family(FONT_CODE)
                            .text_color(theme.text)
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(file.filename.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(badge(
                        format!("+{}", file.additions),
                        theme.success,
                        theme.add_bg,
                    ))
                    .child(badge(
                        format!("−{}", file.deletions),
                        theme.danger,
                        theme.delete_bg,
                    ))
                    .child(
                        button(
                            "open-on-github",
                            "Open on GitHub",
                            ButtonKind::Ghost,
                            theme,
                            cx.listener(|this, _, _, app| {
                                if let Some(detail) = this.github.detail.as_ref() {
                                    if let Some(file) =
                                        detail.selected_file.and_then(|i| detail.files.get(i))
                                    {
                                        let url = file
                                            .blob_url
                                            .clone()
                                            .unwrap_or_else(|| detail.pr.html_url.clone());
                                        app.open_url(&url);
                                    }
                                }
                            }),
                        )
                        .h(px(26.)),
                    ),
            );

        let Some(patch) = file.patch.as_ref() else {
            return div().flex_1().flex().flex_col().child(header).child(
                div().flex_1().flex().items_center().justify_center().child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_faint)
                        .child("No textual patch (binary, renamed or too large)."),
                ),
            );
        };

        let lines = parse_patch(patch);
        let highlighter = cleave_core::syntax::highlight_lines(
            Path::new(&file.filename),
            &lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
        );
        let lines_len = lines.len();
        div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(header)
            .child(
                div().flex_1().min_h(px(0.)).child(
                    uniform_list(
                        "github-patch",
                        lines_len,
                        cx.processor(move |this, range: std::ops::Range<usize>, _window, _app| {
                            let theme = this.theme;
                            range
                                .filter_map(|index| {
                                    let line = lines.get(index)?;
                                    let spans = highlighter.get(index);
                                    Some(patch_row(line, spans, theme))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .h_full(),
                ),
            )
    }
}

fn code_hint(text: &str, theme: Theme) -> Div {
    div()
        .rounded(px(5.))
        .bg(theme.background)
        .border_1()
        .border_color(theme.border)
        .px_2()
        .py_1()
        .font_family(FONT_CODE)
        .text_size(px(11.))
        .text_color(theme.text_muted)
        .child(text.to_string())
}

fn file_status_badge(status: &str, theme: Theme) -> Div {
    let (label, fg, bg) = match status {
        "added" => ("A", theme.success, theme.add_bg),
        "removed" => ("D", theme.danger, theme.delete_bg),
        "renamed" => ("R", theme.info, theme.selection),
        "modified" => ("M", theme.warning, theme.modify_bg),
        _ => ("?", theme.text_muted, theme.surface_raised),
    };
    badge(label, fg, bg)
}

fn checks_panel(checks: Option<&ChecksReport>, theme: Theme) -> Div {
    let mut panel = div()
        .flex()
        .flex_col()
        .gap_1()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.background);
    match checks {
        None => {
            panel = panel.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_faint)
                    .child("Checks not loaded"),
            );
        }
        Some(report) => {
            let state = report.state.unwrap_or(CheckState::Neutral);
            let (fg, bg) = match state {
                CheckState::Success => (theme.success, theme.add_bg),
                CheckState::Failure => (theme.danger, theme.delete_bg),
                CheckState::Pending => (theme.warning, theme.modify_bg),
                CheckState::Neutral => (theme.text_muted, theme.surface_raised),
            };
            let summary = if report.total() == 0 {
                "No checks reported".to_string()
            } else {
                format!(
                    "{} passing · {} failing · {} running",
                    report
                        .total()
                        .saturating_sub(report.failed() + report.pending()),
                    report.failed(),
                    report.pending()
                )
            };
            let header = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(badge(state.label(), fg, bg))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted)
                        .whitespace_nowrap()
                        .child(summary),
                );
            panel = panel.child(header);
            let mut chips = div().flex().items_center().gap_2().flex_wrap();
            for check in report.checks.iter().take(3) {
                let (dot, color) = match check.conclusion.as_deref() {
                    Some("success") => ("●", theme.success),
                    Some("failure") | Some("timed_out") | Some("action_required") => {
                        ("●", theme.danger)
                    }
                    Some("neutral") | Some("skipped") => ("●", theme.text_faint),
                    _ if check.status != "completed" => ("●", theme.warning),
                    _ => ("●", theme.text_muted),
                };
                chips = chips.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_size(px(8.)).text_color(color).child(dot))
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .whitespace_nowrap()
                                .child(check.name.clone()),
                        ),
                );
            }
            if report.checks.len() > 3 || !report.statuses.is_empty() {
                chips = chips.child(div().text_size(px(9.5)).text_color(theme.text_faint).child(
                    format!(
                        "+{} checks",
                        report.checks.len().saturating_sub(3) + report.statuses.len()
                    ),
                ));
            }
            panel = panel.child(chips);
        }
    }
    panel
}

fn pull_row(
    pr: &PullRequest,
    index: usize,
    selected: bool,
    theme: Theme,
    weak: gpui::WeakEntity<CleaveApp>,
) -> gpui::Stateful<Div> {
    let mut row = div()
        .id(SharedString::from(format!("pr-{index}")))
        .flex()
        .flex_col()
        .justify_center()
        .gap_1()
        .h(px(72.))
        .px_3()
        .border_b_1()
        .border_color(theme.border.opacity(0.35))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover));
    if selected {
        row = row.bg(theme.accent_soft);
    }
    row.on_click(move |_, _, app| {
        weak.update(app, |this, cx| {
            this.select_pull(index, cx);
            cx.notify();
        })
        .ok();
    })
    .child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(10.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.accent)
                    .child(format!("#{}", pr.number)),
            )
            .when(pr.draft, |this| {
                this.child(badge("draft", theme.text_muted, theme.surface_raised))
            })
            .child(
                div()
                    .flex_1()
                    .text_size(px(10.))
                    .text_color(theme.text_faint)
                    .text_align(gpui::TextAlign::Right)
                    .child(relative(pr.updated_at.as_str())),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_muted)
                    .child(pr.user.login.clone()),
            ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(Theme::ui_semibold())
                    .text_color(theme.text)
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(pr.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(9.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.text_faint)
                    .child(pr.head.git_ref.clone())
                    .child("→")
                    .child(pr.base.git_ref.clone()),
            ),
    )
}

fn file_row(
    file: &PullFile,
    index: usize,
    selected: bool,
    theme: Theme,
    weak: gpui::WeakEntity<CleaveApp>,
) -> gpui::Stateful<Div> {
    let path = file.filename.clone();
    let (parent, name) = match path.rsplit_once('/') {
        Some((parent, name)) => (format!("{parent}/"), name.to_string()),
        None => (String::new(), path.clone()),
    };
    let mut row = div()
        .id(SharedString::from(format!("pr-file-{index}")))
        .flex()
        .items_center()
        .gap_2()
        .h(px(29.))
        .px_3()
        .border_b_1()
        .border_color(theme.border.opacity(0.25))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover));
    if selected {
        row = row.bg(theme.selection);
    }
    row.on_click(move |_, _, app| {
        weak.update(app, |this, cx| {
            this.select_pull_file(index, cx);
            cx.notify();
        })
        .ok();
    })
    .child(file_status_badge(&file.status, theme))
    .child(
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_1()
            .min_w(px(0.))
            .child(
                div()
                    .text_size(px(9.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.text_faint)
                    .whitespace_nowrap()
                    .child(parent),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .font_family(FONT_CODE)
                    .text_color(theme.text)
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name),
            ),
    )
    .child(
        div()
            .text_size(px(9.))
            .font_family(FONT_CODE)
            .text_color(theme.success)
            .child(format!("+{}", file.additions)),
    )
    .child(
        div()
            .text_size(px(9.))
            .font_family(FONT_CODE)
            .text_color(theme.danger)
            .child(format!("−{}", file.deletions)),
    )
}

fn patch_row(
    line: &cleave_core::patch::PatchLine,
    spans: Option<&Vec<cleave_core::syntax::TokenSpan>>,
    theme: Theme,
) -> Div {
    let (bg, fg, marker) = match line.kind {
        PatchLineKind::Addition => (theme.add_bg, theme.success, "+"),
        PatchLineKind::Deletion => (theme.delete_bg, theme.danger, "−"),
        PatchLineKind::Hunk => (theme.selection, theme.info, ""),
        PatchLineKind::Header => (theme.surface, theme.text_faint, ""),
        PatchLineKind::Context => (theme.background, theme.text_muted, " "),
    };
    let mut code = div()
        .flex()
        .items_center()
        .flex_1()
        .min_w(px(0.))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(11.))
        .font_family(FONT_CODE);
    if let Some(spans) = spans {
        let segments = syntax_segments(&line.text, spans, theme);
        if segments.is_empty() {
            code = code.child(if line.text.is_empty() {
                " ".to_string()
            } else {
                line.text.clone()
            });
        } else {
            for (text, color) in segments {
                code = code.child(
                    div()
                        .whitespace_nowrap()
                        .flex_shrink_0()
                        .text_color(color)
                        .child(text),
                );
            }
        }
    } else {
        code = code.child(line.text.clone());
    }
    if line.kind == PatchLineKind::Hunk || line.kind == PatchLineKind::Header {
        code = div()
            .flex_1()
            .min_w(px(0.))
            .px_2()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_size(px(10.5))
            .font_family(FONT_CODE)
            .text_color(fg)
            .child(line.text.clone());
        return div().flex().items_center().h(px(20.)).bg(bg).child(code);
    }
    div()
        .flex()
        .items_center()
        .h(px(19.))
        .bg(bg)
        .child(
            div()
                .w(px(38.))
                .pr_2()
                .flex()
                .justify_end()
                .text_size(px(9.))
                .font_family(FONT_CODE)
                .text_color(theme.gutter)
                .child(line.old_line.map(|n| n.to_string()).unwrap_or_default()),
        )
        .child(
            div()
                .w(px(38.))
                .pr_2()
                .flex()
                .justify_end()
                .text_size(px(9.))
                .font_family(FONT_CODE)
                .text_color(theme.gutter)
                .child(line.new_line.map(|n| n.to_string()).unwrap_or_default()),
        )
        .child(
            div()
                .w(px(16.))
                .flex()
                .justify_center()
                .text_size(px(10.))
                .font_family(FONT_CODE)
                .text_color(fg)
                .child(marker.to_string()),
        )
        .child(code)
}

fn syntax_segments(
    line: &str,
    spans: &[cleave_core::syntax::TokenSpan],
    theme: Theme,
) -> Vec<(String, gpui::Hsla)> {
    if line.is_empty() {
        return Vec::new();
    }
    let mut boundaries: Vec<usize> = vec![0, line.len()];
    for span in spans {
        boundaries.push(span.start.min(line.len()));
        boundaries.push(span.end.min(line.len()));
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries.retain(|index| line.is_char_boundary(*index));
    let mut out: Vec<(String, gpui::Hsla)> = Vec::new();
    for pair in boundaries.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start >= end {
            continue;
        }
        let color = spans
            .iter()
            .find(|span| span.start <= start && end <= span.end)
            .map(|span| theme.syntax_color(span.kind))
            .unwrap_or(theme.text_muted);
        let text = line[start..end].to_string();
        if let Some(last) = out.last_mut()
            && last.1 == color
        {
            last.0.push_str(&text);
            continue;
        }
        out.push((text, color));
    }
    out
}

fn relative(updated: &str) -> String {
    // GitHub returns RFC 3339. A compact relative label keeps rows short.
    if updated.len() >= 10 {
        updated[..10].to_string()
    } else {
        updated.to_string()
    }
}
