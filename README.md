<p align="center"><img src="assets/cleave.png" width="96" alt="Cleave logo"></p>

# Cleave

[![CI](https://github.com/Abhishekrazy/cleave/actions/workflows/ci.yml/badge.svg)](https://github.com/Abhishekrazy/cleave/actions/workflows/ci.yml)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](https://www.rust-lang.org)

**Split the difference. Keep the good parts.**

Cleave is a visual diff and merge tool for **files, folders and version-controlled projects**, written from scratch in Rust with [GPUI](https://gpui.rs). It compares files side by side with line and word level highlighting, merges three versions with reviewable conflict cards, scans directory trees, reads Git status and history, and connects to GitHub to inspect pull requests, changed files and CI checks.

Cleave is a native desktop application. No Electron, no web view, no C bindings — one Rust binary and a GPU-rendered interface.

[Download the Windows build](https://github.com/Abhishekrazy/cleave/releases/latest) · [View the source](https://github.com/Abhishekrazy/cleave)

![Cleave comparing two files](docs/screenshots/diff.png)

## What it does

### Files
- Side-by-side diff with aligned rows, line numbers, syntax highlighting and word-level highlights on changed lines.
- **Directional merge arrows** between the panes: click `→` to copy a change block to the right file, `←` to copy it to the left. The gutter colors track the change block, so matching lines are easy to follow.
- `+ / − / ~` change counters and per-hunk navigation (`F7` / `Shift+F7`).
- Edits stay in memory until you save: `Ctrl+S` writes the modified side back to disk, preserving the original encoding (UTF-8/BOM/UTF-16) and line ending. The **unsaved** badge and toolbar Save button make the state explicit.
- Handles UTF-8 (including BOM), UTF-16 LE/BE, CRLF, missing final newlines, binary files and very large files.
- Swap sides, browse for files, or pass paths on the command line.

### Three-way merge
- Base / ours / theirs inputs, diff3-style merge with identical-change collapsing.
- Conflicting regions become cards showing all three versions. Choose **ours**, **base**, **theirs** or **both**, then save the merged result to the working file.
- A conflict toolbar stays visible while the preview scrolls, and resolving one conflict advances to the next.

![Three-way merge with conflict cards](docs/screenshots/merge.png)

### Folders
- Recursive comparison with content hashing (FNV-1a) rather than timestamps alone.
- Status for same, modified, left-only, right-only, type changes and errors.
- Filter paths, show differences only, and click any row to open it side by side.
- Sensible ignores by default: `.git`, `target`, `node_modules`, caches.

![Folder comparison](docs/screenshots/folders.png)

### Git
- Detects the repository from any path inside it, using the system `git` executable.
- Working tree status, branch, upstream, ahead/behind, and recent commits.
- Click a changed file to diff **HEAD ↔ working tree**; click a commit to inspect the commit against its parent.
- No libgit2 or C toolchain.

![Git status and history](docs/screenshots/git.png)

### GitHub
- Lists open pull requests for the repository's `origin` remote.
- Shows PR metadata, changed files, additions/deletions and CI check runs.
- Renders each file's unified patch with line numbers and syntax coloring.
- Opens the file or pull request in your browser when you need the full context.

![Pull request files and checks](docs/screenshots/github.png)

## Install

### Platform support

- **Windows 10/11** — supported, released and covered by CI (tests, self-test and app build).
- **Linux** — the core crate is CI-tested; the GPUI shell targets X11/Wayland and builds, but the GUI is not yet in CI.
- **macOS** — untested; the code should compile against GPUI's macOS backend.

### Windows

Requirements:
- Rust 1.88 or newer (stable)
- Visual Studio Build Tools with the MSVC toolchain
- Windows 10 SDK (for the `fxc` shader compiler used by release builds)

```powershell
git clone https://github.com/Abhishekrazy/cleave.git
cd cleave
cargo build --release
.\target\release\cleave.exe
```

If `cargo` cannot find the MSVC linker, run from a **Developer PowerShell for VS** or call `VsDevCmd.bat` first. If a release build cannot find `fxc.exe`, set `GPUI_FXC_PATH` to your SDK copy. Debug builds skip shader compilation.

### Linux

The core crate and its tests are platform independent. The GPUI shell targets X11/Wayland and needs the usual development packages (X11/Wayland headers, `libxkbcommon`, fontconfig, OpenGL). Build with:

```bash
cargo build --release
```

Linux support is less exercised than Windows; issue reports are welcome.

## Use it

```text
cleave                                             # empty compare screen
cleave samples/files/left.rs samples/files/right.rs # two-way file diff
cleave --merge samples/merge/base.rs samples/merge/ours.rs samples/merge/theirs.rs
cleave --folders samples/trees/before samples/trees/after
cleave --repo .                                    # open the Git tab
cleave --repo . --github                           # open the GitHub tab
```

Ready-made inputs for every mode live in [samples](samples/README.md).

## Preferences

`Ctrl+,` or **☰ → Preferences** opens a tabbed preferences dialog. Changes are written to `%APPDATA%\Cleave\settings.json` (or `~/.config/cleave/settings.json`) immediately.

- **Editor** — font size, tab width, line numbers, whitespace rendering, syntax highlighting and line wrapping.
- **Folder Comparisons** — shallow size/timestamp comparison, ignore symbolic links, size and modification-time columns.
- **File Filters** — wildcard patterns (`*`, `?`) that are skipped during folder scans, with per-rule enable/disable and add/remove.
- **Text Filters** — exact, trailing-whitespace, or all-whitespace comparison. These affect matching only; saved files keep their original whitespace.

![Preferences](docs/screenshots/preferences.png)

## Themes

Cleave ships with a dark theme and a light theme. Switch from **☰ → Light Theme** or **Preferences → Editor → Appearance**; the choice is saved in your settings.

The light palette keeps the same amber accent and green/red diff colours but uses a paper background, dark text and softer overlays for daytime use.

![Light theme](docs/screenshots/light.png)

## Brand

The mark is a **square wordmark**: CLEAVE in a heavy, high-contrast rounded block typeface — thin left stems and thick right slabs — crushed into a 3 × 2 grid (CLE over AVE): cream letters on a slate square over an orange field. The panel and tile corners use the same rounding language as the letters. The L uses a thicker override stem (`.34`) so it balances the heavy slabs. The typeface was customised with the [LayByTheLake](https://laybythelake.com/editor/) font editor (a grid-based "WizardWorks"-style custom font system), and the six glyphs are embedded as vector paths, so the mark renders identically without any fonts installed. Design parameters and glyph paths are recorded in `assets/cleave-font.json`.

The [brand board](docs/brand.html) documents the construction grid, palette, application mockup and scale. Vector sources, the dark variant and the Windows icon are in [assets](assets/).

![Cleave brand board](docs/screenshots/brand.png)

## Diff controls

A utility bar above the diff carries each side's encoding and size, the `+ / − / ~` counters, hunk navigation and the display controls. The pane headers now hold only the file names and paths, so the left and right names line up in equal-width panes.

- **Display** — line numbers, whitespace, wrapping and syntax highlighting.
- **Encoding** — re-open both sides as UTF-8, UTF-8 BOM, UTF-16 LE/BE or Latin-1. Saving preserves the selected encoding.
- **Syntax** — override the detected language for highlighting.
- **Ln** — jump to a line number.

Drag the centre gutter (the column with the `→` / `←` copy arrows) to resize the two panes. The cursor changes to a horizontal resize handle, and both the headers and every diff row follow the new split.

![Resized panes](docs/screenshots/split.png)

With wrapping off, a horizontal scroll bar appears whenever a line is wider than its pane; the arrows page left and right, and clicking the track moves by a page. Line numbers and change arrows stay pinned while the code scrolls. Wrapping makes rows as tall as they need to be so syntax colours, word highlights and the change arrows keep working.

![Wrapped lines](docs/screenshots/wrap.png)

## Application menu

The header keeps only the mode tabs and a compact **☰** menu, which holds the actions that used to need separate buttons:

- **Save As…**, **Save All**, **Revert Files…**
- **Open Externally**, **Refresh Comparison** (`F5`)
- **Find…** (`Ctrl+F`) with a live match counter, previous/next and close
- **View** toggles for line numbers, whitespace, wrapping, syntax highlighting and remembering the comparison
- **Comparison** navigation for previous/next change
- **Preferences**, **Keyboard Shortcuts**, **Help**, **About Cleave** and **Quit**

Tabs and menu rows highlight on hover, and the active tab stays on the accent colour so the current cursor target and current mode are both visible.

![Application menu](docs/screenshots/menu.png)

![About Cleave](docs/screenshots/about.png)

## Closing and restoring

Closing the window or pressing `Ctrl+Q` with unsaved edits opens a confirmation dialog with **Save**, **Close without Saving** and **Cancel**. Each unsaved side is listed before you decide.

The **Remember this comparison for the next launch** checkbox stores the left/right (and three-way base) paths and the pane split in `session.json`. On the next launch with no command-line paths, Cleave reopens that comparison and shows *Restored the previous comparison* in the status bar. Unchecking it clears the stored session.

![Close confirmation](docs/screenshots/close.png)

## Keyboard reference

`F1` or **☰ → Keyboard Shortcuts** opens a reference grouped by General, Tabs, Panes, File comparison, Folder comparison and GitHub.

![Keyboard shortcuts](docs/screenshots/shortcuts.png)

| Key | Action |
| --- | --- |
| `F1` | Keyboard shortcut reference |
| `F2` / `F3` / `F4` | Folders / Git / GitHub |
| `F7` / `Shift+F7` | Next / previous change |
| `Alt+↓` / `Alt+↑` | Next / previous change |
| `Alt+→` / `Alt+←` | Copy the current change right / left |
| `Ctrl+S` | Save the changed side(s) |
| `Ctrl+F` | Find in the current diff |
| `F5` | Refresh the current comparison |
| `Ctrl+O` / `Ctrl+Shift+O` | Choose left / right file |
| `Ctrl+,` | Preferences |
| `Ctrl+W` | Close the current comparison |
| `Ctrl+Q` | Quit |
| `Ctrl+1…4` | Files / Folders / Git / GitHub |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous mode |
| `Enter` (in a path field) | Run the comparison |
| `Esc` | Close a dialog or leave a field |

## GitHub authentication

Cleave never asks for a password and never sends your token anywhere except `api.github.com`. Token resolution order:

1. `GITHUB_TOKEN`, `GH_TOKEN` or `CLEAVE_GITHUB_TOKEN` environment variable
2. `gh auth token` when the GitHub CLI is signed in
3. `~/.cleave/token` (or `%USERPROFILE%\.cleave\token` on Windows)

The token stays in memory; it is not written to logs or disk by Cleave. Public repositories need no special scope. For private repositories and their pull request files and checks, use a token with read access to that repository — the classic `repo` scope, or a fine-grained token with **Contents**, **Pull requests** and **Checks** read permissions. If you use the token file, restrict it to your account:

```bash
chmod 600 ~/.cleave/token
```

On Windows, the file inherits your user profile ACL; do not commit it or place it in a shared folder.

## Verify without a window

Cleave ships a headless self-test that exercises diffing, merging, patch parsing, syntax highlighting, encodings, directory comparison, Git and (optionally) the GitHub API:

```bash
cargo run -p cleave-core --bin cleave-selftest
cargo run -p cleave-core --bin cleave-selftest -- --online
cargo test --workspace
```

The self-test exits non-zero on failure and prints a table of checks. It is used by CI on Windows.

## Project layout

```text
crates/cleave-core/   diff, merge, folders, git, github, syntax, patch, text, selftest
crates/cleave-app/    GPUI application: theme, widgets, Files/Folders/Git/GitHub views
docs/                 architecture notes and screenshots
```

- [Architecture](docs/ARCHITECTURE.md)
- [Changelog](CHANGELOG.md)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)

## Status

Cleave is a focused 0.1 release. Known limits:

- Diffs start read-only for Git snapshots and GitHub patches; file-to-file comparisons become editable once both sides exist on disk.
- Edits are single-level (copy a block one way); there is no undo history yet.
- Wrapping is paused for diffs larger than 4,000 rows so very large files stay responsive; the status strip says so.
- Session restore currently covers file comparisons (including three-way merges); folder, Git and GitHub snapshots are not stored.
- Text filtering covers whitespace; custom regular-expression filters are not part of this release.
- Find searches the current diff; Replace is not implemented yet.
- Version-control ordering preferences (compare/merge pane order) are not implemented because Git and GitHub access is read-only.
- Git and GitHub integration are read-only (no staging, committing or reviewing).
- Windows is the primary platform; Linux builds should work but are not yet part of CI.

## License

Cleave is free software: you can redistribute it and/or modify it under the terms of the **GNU General Public License, version 3 or (at your option) any later version**. See [LICENSE](LICENSE).

Copyright (C) 2026 Abhishek razy. Every source file carries an SPDX header of `GPL-3.0-or-later`; the GPL text itself is the standard version 3 notice.

The UI is built with **GPUI** from Zed Industries (Apache-2.0). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Contributors

- **[Abhishekrazy](https://github.com/Abhishekrazy)** (Abhishek razy) — product, design, implementation and maintenance
- **DeepSeek** — AI pair programmer and co-author: architecture, implementation, tests and documentation

DeepSeek's contributions are recorded in the repository authors, commit co-author trailers and the [`CONTRIBUTORS.md`](CONTRIBUTORS.md) file. Cleave was built as a from-scratch project. Its interface follows the long tradition of side-by-side diff and merge tools; no code was copied from another diff application.

[![](https://img.shields.io/badge/powered_by-dsh-4D6BFE?style=flat-square&logo=deepseek&logoColor=white)](https://github.com/deepseek-ai/deepseek-harness)



