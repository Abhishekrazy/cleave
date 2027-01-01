# Changelog

All notable changes to Cleave are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.7] - 2027-01-01

### Changed

- Redesigned the mark as a **square CLEAVE wordmark**: all six letters in a
  heavy, rounded block typeface crushed into two rows (CLE over AVE) on a slate
  square over an orange field, in the cream/slate/orange palette. The typeface
  was customised in the [LayByTheLake](https://laybythelake.com/editor/) font
  editor (thin/thick contrast: grid stops `.16 / .62` and `.19 .40 .60 .81`, per-letter L override with a `.34` thick stem, corner radius 14,
  Y-stretch 122 %, tracking 6, line 12) and a connected custom V contour was
  added; glyphs are embedded as vector paths, so no font is needed at runtime.
- Added a dark variant (`assets/cleave-dark.svg`) and `assets/cleave-font.json`
  recording the font design and glyph paths.
- Regenerated the 512 px PNG and multi-size ICO from the new wordmark, so the
  Windows title bar/taskbar show it.
- Updated the brand board (`docs/brand.html`, rendered to
  `docs/screenshots/brand.png`) for the new construction grid, palette and
  glyph system, plus the construction diagram `docs/brand/construction.svg`.

## [0.3.6] - 2027-01-01

### Changed

- Simplified the logo to a single bold geometric **C** on an amber rounded
  square, replacing the two-page/diamond illustration. The new mark has one
  shape and two colours so it stays readable at 16 px.
- Added `assets/cleave.ico` (16–256 px) and embedded it in the Windows
  executable, so the title bar and taskbar now show the Cleave icon.

## [0.3.5] - 2026-12-09

### Added

- A light theme alongside the existing dark theme, with a palette tuned for
  paper-white surfaces, dark text, syntax colours and diff tints. Switch it from
  the application menu or Preferences; the choice persists.
- A new Cleave logo (`assets/cleave.svg` and PNG) showing two file pages with a
  changed line each, merging through an amber diamond.
- Theme-aware modal backdrops so dialogs are not over-dimmed in light mode.

## [0.3.4] - 2026-12-08

### Added

- A close confirmation dialog listing unsaved sides, with Save, Close without
  Saving and Cancel. It is shown for the window close button and `Ctrl+Q`.
- Optional session restore: the last file comparison paths and pane split are
  written to `session.json` and reopened on the next launch when no paths are
  given on the command line.
- Menu actions for Quit and About.

## [0.3.3] - 2026-12-08

### Added

- A compact application menu behind the header **☰** button, replacing the
  separate preferences/help/version controls.
- Menu actions for Save As, Save All, Revert Files, Open Externally, Refresh
  Comparison, Find, view toggles, change navigation, Preferences, Keyboard
  Shortcuts, Help and About.
- A find bar with live match count and previous/next navigation (`Ctrl+F`).
- Stronger hover highlighting on mode tabs and menu rows, with the active tab
  kept on the accent colour.

## [0.3.2] - 2026-12-08

### Changed

- Moved the encoding/size, change counters and hunk navigation out of the right
  pane header into a utility bar above the diff. Both pane headers now use the
  same structure, so file names line up.
- The two panes can be resized by dragging the centre gutter; headers, rows,
  wrapping and horizontal scrolling all follow the new split ratio.

## [0.3.1] - 2026-12-08

### Added

- Optional line wrapping that grows rows to fit, preserving syntax colours,
  word highlights, line numbers and copy arrows.
- A horizontal scroll bar for unwrapped wide lines, with page arrows and a
  position thumb; gutters stay fixed while code scrolls.
- Plain-text diffs now render even when no syntax spans exist.

## [0.3.0] - 2026-12-08

### Added

- A tabbed Preferences dialog (Editor, Folder Comparisons, File Filters,
  Text Filters) with immediate, persisted settings in the user profile.
- Keyboard shortcuts for modes, files, changes and saving, plus an `F1`
  shortcut reference grouped by task.
- A per-file control strip: Display toggles, forced encoding reload
  (UTF-8/BOM/UTF-16/Latin-1), syntax override and go-to-line.
- Configurable folder filters with wildcard patterns, shallow size/timestamp
  comparison, symbolic-link skipping and optional size/modified columns.
- Whitespace-insensitive comparison modes (exact, ignore trailing, ignore all)
  without rewriting the files.
- Line numbers, whitespace rendering, syntax highlighting and font size are now
  live display preferences.

## [0.2.0] - 2026-12-08

### Added

- Directional merge arrows between the side-by-side panes. The `→` arrow copies
  a change block to the right file, `←` copies it to the left, and the center
  gutter shows a colored connector through the whole block.
- In-memory editing for file comparisons with dirty tracking, an **unsaved**
  badge, a toolbar **Save** button, and `Ctrl+S`. Saving writes only the sides
  that were changed and preserves the original line endings.
- A headless core check for copying hunks in both directions.

### Fixed

- Merge commits in the Git tab are compared against their first parent, so
  their patches and file lists are no longer empty.

## [0.1.0] - 2026-12-07

### Added

- Side-by-side file diff with aligned rows, line numbers, syntax highlighting
  and word-level highlights.
- Patience diff with a bounded LCS fallback, plus change navigation with
  `F7` / `Shift+F7`.
- Three-way merge with diff3-style conflict detection, conflict cards, per-side
  resolution and saving back to the working file.
- Recursive directory comparison with content hashing, filtering, status
  counts and one-click file diffing.
- Git tab with working tree status, branch/upstream tracking, recent commits,
  HEAD diffs and commit diffs.
- GitHub tab with open pull requests, changed files, CI checks and unified
  patch rendering.
- Native file and folder pickers, command-line entry points and a headless
  self-test binary.
- Windows CI, release workflow and GPL-3.0-or-later licensing.

[0.3.7]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.7
[0.3.6]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.6
[0.3.5]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.5
[0.3.4]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.4
[0.3.3]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.3
[0.3.2]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.2
[0.3.1]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.1
[0.3.0]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.3.0
[0.2.0]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.2.0
[0.1.0]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.1.0


