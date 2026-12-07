# Contributing to Cleave

Thanks for helping. Cleave is GPL-3.0-or-later; by contributing you agree that
your changes are licensed under the same terms.

## Before you start

- Open an issue for anything larger than a small fix so the design can be
  discussed first.
- Keep the pure-Rust constraint: no C/C++ dependencies and no Electron/web
  runtime. Shelling out to the system `git` binary is the only external
  process used by the application, and it is optional outside the Git tab.
- The core crate must stay UI-agnostic and headless.

## Build

Windows:

```powershell
# from a Developer PowerShell for VS, or after calling VsDevCmd.bat
cargo build
cargo test --workspace
cargo run -p cleave-core --bin cleave-selftest
```

Release builds also need the Windows SDK's `fxc.exe` for GPUI's shaders; set
`GPUI_FXC_PATH` if the default lookup fails.

Linux:

```bash
cargo test -p cleave-core
cargo build
```

## Checks

Every change should pass:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p cleave-core --bin cleave-selftest
```

If you touch diff, merge, folder comparison or the GitHub client, add or extend
tests in the core crate and the self-test. UI changes should be checked on a
real window at 100% and 125% scaling.

## Style

- Rust 2024 edition, `rustfmt` defaults.
- Prefer small, pure functions in the core and thin view code in the app.
- Do not block the UI thread with file scans, Git or network calls.
- Error messages should tell the user what to do next, not just what failed.
- Keep the interface quiet: the diff carries the color, not the chrome.

## Commits

Use imperative subjects, for example `fix: align rows after a replaced block`.
Reference an issue when one exists. Do not add generated files or editor
configuration beyond the shared `.editorconfig`.

## Code of conduct

Be direct, be kind, assume good faith. Harassment or personal attacks are not
welcome.

