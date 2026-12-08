// SPDX-License-Identifier: GPL-3.0-or-later

//! User preferences and their on-disk representation.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use cleave_core::diff::WhitespaceMode;

use crate::theme::ThemeMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhitespaceSetting {
    #[default]
    Exact,
    IgnoreTrailing,
    IgnoreAll,
}

impl WhitespaceSetting {
    pub fn to_mode(self) -> WhitespaceMode {
        match self {
            WhitespaceSetting::Exact => WhitespaceMode::Exact,
            WhitespaceSetting::IgnoreTrailing => WhitespaceMode::IgnoreTrailing,
            WhitespaceSetting::IgnoreAll => WhitespaceMode::IgnoreAll,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WhitespaceSetting::Exact => "Exact whitespace",
            WhitespaceSetting::IgnoreTrailing => "Ignore trailing whitespace",
            WhitespaceSetting::IgnoreAll => "Ignore all whitespace",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub editor: EditorSettings,
    pub folders: FolderSettings,
    pub compare: CompareSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub font_size: f32,
    pub tab_width: usize,
    pub show_line_numbers: bool,
    pub show_whitespace: bool,
    pub syntax_highlighting: bool,
    pub wrap_lines: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_size: 11.5,
            tab_width: 4,
            show_line_numbers: true,
            show_whitespace: false,
            syntax_highlighting: true,
            wrap_lines: false,
        }
    }
}

impl EditorSettings {
    pub fn row_height(&self) -> f32 {
        (self.font_size * 1.65 + 2.0).max(18.0)
    }

    pub fn tab_width(&self) -> usize {
        self.tab_width.clamp(1, 12)
    }

    pub fn font_size(&self) -> f32 {
        self.font_size.clamp(9.0, 22.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderSettings {
    pub shallow: bool,
    pub ignore_symlinks: bool,
    pub show_size: bool,
    pub show_modified: bool,
    pub filters: Vec<FilterRule>,
}

impl Default for FolderSettings {
    fn default() -> Self {
        Self {
            shallow: false,
            ignore_symlinks: false,
            show_size: true,
            show_modified: false,
            filters: default_filters(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FilterRule {
    pub pattern: String,
    pub active: bool,
}

impl FilterRule {
    pub fn new(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
            active: true,
        }
    }
}

fn default_filters() -> Vec<FilterRule> {
    [
        ".git",
        ".hg",
        ".svn",
        "node_modules",
        "target",
        "__pycache__",
        "*.tmp",
        "*.bak",
    ]
    .into_iter()
    .map(FilterRule::new)
    .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CompareSettings {
    pub whitespace: WhitespaceSetting,
}

impl Default for CompareSettings {
    fn default() -> Self {
        Self {
            whitespace: WhitespaceSetting::Exact,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = settings_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        fs::write(path, json)
    }

    pub fn active_filters(&self) -> Vec<String> {
        self.folders
            .filters
            .iter()
            .filter(|rule| rule.active && !rule.pattern.trim().is_empty())
            .map(|rule| rule.pattern.trim().to_string())
            .collect()
    }
}

pub fn settings_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("Cleave").join("settings.json");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("cleave")
            .join("settings.json");
    }
    PathBuf::from("cleave-settings.json")
}
