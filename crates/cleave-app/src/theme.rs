// SPDX-License-Identifier: GPL-3.0-or-later

//! Cleave's visual language: a dark, quiet shell that lets the diff carry the
//! color.

use gpui::{FontWeight, Hsla, rgb};

pub const FONT_UI: &str = "Segoe UI";
pub const FONT_CODE: &str = "Cascadia Mono";

pub fn color(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub background: Hsla,
    pub surface: Hsla,
    pub surface_raised: Hsla,
    pub surface_hover: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_text: Hsla,
    pub selection: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub info: Hsla,
    pub add_bg: Hsla,
    pub add_word: Hsla,
    pub delete_bg: Hsla,
    pub delete_word: Hsla,
    pub modify_bg: Hsla,
    pub gutter: Hsla,
    pub conflict_bg: Hsla,
    pub code_keyword: Hsla,
    pub code_string: Hsla,
    pub code_comment: Hsla,
    pub code_number: Hsla,
    pub code_type: Hsla,
    pub code_function: Hsla,
    pub code_property: Hsla,
    pub code_tag: Hsla,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            background: color(0x0a0d11),
            surface: color(0x10151b),
            surface_raised: color(0x161d25),
            surface_hover: color(0x1c252f),
            border: color(0x222c36),
            border_strong: color(0x33404d),
            text: color(0xe8eef4),
            text_muted: color(0x93a1af),
            text_faint: color(0x5f6b78),
            accent: color(0xf0b429),
            accent_soft: color(0x3a2c0f),
            accent_text: color(0x1a1304),
            selection: color(0x203244),
            danger: color(0xf07178),
            success: color(0x5ac98b),
            warning: color(0xe0b257),
            info: color(0x6cb6ff),
            add_bg: color(0x10251c),
            add_word: color(0x1d4a34),
            delete_bg: color(0x28161a),
            delete_word: color(0x52242b),
            modify_bg: color(0x221d12),
            gutter: color(0x7c8a98),
            conflict_bg: color(0x2a2114),
            code_keyword: color(0xe59ac0),
            code_string: color(0x9ed48a),
            code_comment: color(0x6d7d8c),
            code_number: color(0xe2b76f),
            code_type: color(0x76c7d8),
            code_function: color(0x8fb8f2),
            code_property: color(0xd6c48f),
            code_tag: color(0xf08f6e),
        }
    }

    pub fn ui_bold() -> FontWeight {
        FontWeight::SEMIBOLD
    }

    pub fn ui_semibold() -> FontWeight {
        FontWeight::MEDIUM
    }

    pub fn syntax_color(&self, kind: crate::core::syntax::TokenKind) -> Hsla {
        use crate::core::syntax::TokenKind;
        match kind {
            TokenKind::Keyword => self.code_keyword,
            TokenKind::String => self.code_string,
            TokenKind::Comment => self.code_comment,
            TokenKind::Number => self.code_number,
            TokenKind::Type => self.code_type,
            TokenKind::Function => self.code_function,
            TokenKind::Property => self.code_property,
            TokenKind::Tag => self.code_tag,
            TokenKind::Operator => self.text,
        }
    }
}
