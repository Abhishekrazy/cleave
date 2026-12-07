// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless verification for Cleave.
//!
//! Run with `cargo run -p cleave-core --bin cleave-selftest`, or add `--online`
//! to include a GitHub API call using the resolved token and the current
//! repository's origin.

fn main() {
    let online = std::env::args().any(|arg| arg == "--online");
    let report = cleave_core::selftest::run(online);
    report.print();
    if !report.is_ok() {
        std::process::exit(1);
    }
}

