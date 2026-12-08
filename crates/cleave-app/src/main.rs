// SPDX-License-Identifier: GPL-3.0-or-later

//! Cleave — a visual diff and merge tool for files, folders and repositories.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod session;
mod settings;
mod theme;
mod ui;
mod views;

pub use cleave_core as core;

use gpui::{
    App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};

use crate::app::CleaveApp;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1360.), px(860.)), cx);
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1000.), px(620.))),
                    app_id: Some("cleave".to_string()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Cleave".into()),
                        appears_transparent: false,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                |_, cx| cx.new(CleaveApp::new),
            )
            .expect("could not open the Cleave window");
        handle
            .update(cx, |app, window, cx| {
                app.after_window(cx);
                let weak = cx.entity().downgrade();
                window.on_window_should_close(cx, move |_window, cx| {
                    let mut allow = false;
                    let _ = weak.update(cx, |app, cx| {
                        allow = app.should_close_window(cx);
                    });
                    allow
                });
            })
            .ok();
        cx.activate(true);
    });
}
