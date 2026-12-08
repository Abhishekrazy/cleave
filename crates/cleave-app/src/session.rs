// SPDX-License-Identifier: GPL-3.0-or-later

//! The last comparison, remembered across launches when requested.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Session {
    pub left: String,
    pub right: String,
    pub base: String,
    pub pane_ratio: f32,
}

pub fn path() -> PathBuf {
    crate::settings::settings_path().with_file_name("session.json")
}

pub fn load() -> Option<Session> {
    let text = std::fs::read_to_string(path()).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save(session: &Session) -> Result<(), String> {
    let path = path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let text = serde_json::to_string_pretty(session).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| error.to_string())
}

pub fn clear() {
    let _ = std::fs::remove_file(path());
}
