// SPDX-License-Identifier: GPL-3.0-or-later

//! Small reusable pieces of the Cleave interface: text fields, buttons and
//! badges. Everything is drawn with plain GPUI elements so the app stays a
//! single pure-Rust binary.

use gpui::{
    App, Div, ElementId, FocusHandle, Hsla, KeyDownEvent, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use crate::theme::{FONT_CODE, FONT_UI, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputOutcome {
    Unchanged,
    Changed,
    Submit,
}

/// A minimal single-line text field state with a byte-indexed cursor.
#[derive(Clone)]
pub struct InputState {
    pub value: String,
    pub cursor: usize,
    pub placeholder: SharedString,
    pub focus: FocusHandle,
}

impl InputState {
    pub fn new(focus: FocusHandle, placeholder: impl Into<SharedString>) -> Self {
        Self {
            value: String::new(),
            cursor: 0,
            placeholder: placeholder.into(),
            focus,
        }
    }

    pub fn set(&mut self, value: impl Into<String>) {
        self.value = value.into();
        self.cursor = self.value.len();
    }

    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
    }

    pub fn trimmed(&self) -> &str {
        self.value.trim()
    }

    fn prev_boundary(&self) -> usize {
        if self.cursor == 0 {
            return 0;
        }
        let mut index = self.cursor - 1;
        while index > 0 && !self.value.is_char_boundary(index) {
            index -= 1;
        }
        index
    }

    fn next_boundary(&self) -> usize {
        if self.cursor >= self.value.len() {
            return self.value.len();
        }
        let mut index = self.cursor + 1;
        while index < self.value.len() && !self.value.is_char_boundary(index) {
            index += 1;
        }
        index
    }

    pub fn insert(&mut self, text: &str) {
        let text: String = text
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect();
        self.value.insert_str(self.cursor, &text);
        self.cursor += text.len();
    }

    pub fn handle_key(&mut self, event: &KeyDownEvent, cx: &App) -> InputOutcome {
        let keystroke = &event.keystroke;
        let secondary = keystroke.modifiers.control || keystroke.modifiers.platform;
        if secondary {
            if keystroke.key.eq_ignore_ascii_case("v") {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let first_line = text.lines().next().unwrap_or("").to_string();
                    self.insert(&first_line);
                    return InputOutcome::Changed;
                }
            }
            if keystroke.key.eq_ignore_ascii_case("a") {
                self.cursor = self.value.len();
                return InputOutcome::Unchanged;
            }
            return InputOutcome::Unchanged;
        }
        match keystroke.key.as_str() {
            "backspace" => {
                if self.cursor > 0 {
                    let prev = self.prev_boundary();
                    self.value.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            "delete" => {
                if self.cursor < self.value.len() {
                    let next = self.next_boundary();
                    self.value.replace_range(self.cursor..next, "");
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            "left" => {
                self.cursor = self.prev_boundary();
                InputOutcome::Unchanged
            }
            "right" => {
                self.cursor = self.next_boundary();
                InputOutcome::Unchanged
            }
            "home" => {
                self.cursor = 0;
                InputOutcome::Unchanged
            }
            "end" => {
                self.cursor = self.value.len();
                InputOutcome::Unchanged
            }
            "enter" => InputOutcome::Submit,
            "tab" | "escape" => InputOutcome::Unchanged,
            _ => {
                if let Some(text) = &keystroke.key_char
                    && !text.is_empty()
                {
                    self.insert(text);
                    return InputOutcome::Changed;
                }
                InputOutcome::Unchanged
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn button<F>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    theme: Theme,
    on_click: F,
) -> Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
{
    let (bg, fg, border) = match kind {
        ButtonKind::Primary => (theme.accent, theme.accent_text, theme.accent),
        ButtonKind::Secondary => (theme.surface_raised, theme.text, theme.border_strong),
        ButtonKind::Ghost => (theme.surface, theme.text_muted, theme.surface),
        ButtonKind::Danger => (theme.delete_bg, theme.danger, theme.border),
    };
    let hover = match kind {
        ButtonKind::Primary => theme.accent.opacity(0.9),
        ButtonKind::Secondary | ButtonKind::Ghost => theme.surface_hover,
        ButtonKind::Danger => theme.delete_word,
    };
    let label: SharedString = label.into();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(32.))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .text_size(px(12.5))
        .font_family(FONT_UI)
        .font_weight(if kind == ButtonKind::Primary {
            Theme::ui_bold()
        } else {
            Theme::ui_semibold()
        })
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_click(on_click)
        .child(label)
}

pub fn badge(label: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(20.))
        .px(px(6.))
        .rounded(px(5.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(10.5))
        .font_weight(Theme::ui_bold())
        .font_family(FONT_UI)
        .whitespace_nowrap()
        .child(label.into())
}

/// Render the frame of a text field. The caret is drawn at the cursor.
pub fn text_field(
    state: &InputState,
    theme: Theme,
    id: impl Into<ElementId>,
    prefix: Option<SharedString>,
    focused: bool,
    placeholder: Option<SharedString>,
) -> Stateful<Div> {
    let empty = state.value.is_empty();
    let before = &state.value[..state.cursor];
    let after = &state.value[state.cursor..];
    let shown_placeholder = placeholder.unwrap_or_else(|| state.placeholder.clone());
    let text_color = if empty { theme.text_faint } else { theme.text };

    let content = div()
        .flex()
        .items_center()
        .justify_end()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_hidden()
        .when(empty, |this| {
            this.child(
                div()
                    .whitespace_nowrap()
                    .text_color(theme.text_faint)
                    .text_size(px(12.))
                    .font_family(FONT_CODE)
                    .child(shown_placeholder),
            )
        })
        .when(!empty, |this| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_color(text_color)
                            .text_size(px(12.))
                            .font_family(FONT_CODE)
                            .child(SharedString::from(before.to_string())),
                    )
                    .when(focused, |this| {
                        this.child(
                            div()
                                .flex_shrink_0()
                                .w(px(1.5))
                                .h(px(15.))
                                .bg(theme.accent)
                                .rounded(px(1.)),
                        )
                    })
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_color(text_color)
                            .text_size(px(12.))
                            .font_family(FONT_CODE)
                            .child(SharedString::from(after.to_string())),
                    ),
            )
        });

    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(34.))
        .px_2()
        .rounded(px(7.))
        .bg(theme.surface)
        .border_1()
        .border_color(if focused {
            theme.accent.opacity(0.7)
        } else {
            theme.border
        })
        .track_focus(&state.focus)
        .cursor(gpui::CursorStyle::IBeam)
        .min_w(px(0.))
        .when_some(prefix, |this, prefix| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(26.))
                    .h(px(22.))
                    .rounded(px(5.))
                    .bg(theme.accent_soft)
                    .text_color(theme.accent)
                    .text_size(px(10.5))
                    .font_weight(Theme::ui_bold())
                    .child(prefix),
            )
        })
        .child(content)
}

pub fn key_hint(text: impl Into<SharedString>, theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(20.))
        .px(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme.border)
        .text_color(theme.text_faint)
        .text_size(px(10.))
        .font_family(FONT_CODE)
        .child(text.into())
}
