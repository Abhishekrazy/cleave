# Architecture

Cleave is split into a headless core and a GPUI shell. Everything that decides
*what* the tool shows lives in `cleave-core`; everything that decides *where it
goes on screen* lives in `cleave-app`.

```text
┌──────────────────────────── cleave-app (GPUI) ────────────────────────────┐
│ main.rs      window + CLI                                                  │
│ app.rs       root entity, modes, navigation, background tasks             │
│ theme.rs     palette and type choices                                     │
│ ui.rs        text fields, buttons, badges                                 │
│ views/       files, folders, git, github                                  │
└───────────────────────────────────┬───────────────────────────────────────┘
                                    │ plain Rust types
┌───────────────────────────────────▼───────────────────────────────────────┐
│ cleave-core                                                               │
│ diff.rs       patience diff, word diff, hunks                             │
│ merge.rs      diff3-style three-way merge                                 │
│ filesystem.rs recursive folder comparison                                 │
│ git.rs        system-git repository access                                │
│ github.rs     GitHub REST client                                          │
│ syntax.rs     small language highlighter                                  │
│ patch.rs      unified patch parser                                        │
│ text.rs       decoding, encodings, hashing                                │
│ selftest.rs   headless verification                                       │
└───────────────────────────────────────────────────────────────────────────┘
```

The core has no UI dependency. It is unit-tested, exercised by the headless
self-test, and could be reused by a CLI or another front end.

## Diffing

`diff::FileDiff` turns two strings into aligned rows:

1. Text is split into display lines, normalizing `\r\n` and remembering whether
   the file ended with a newline.
2. `match_lines` finds equal lines using a **patience diff**: lines unique on
   both sides become anchors, and the longest increasing subsequence of the
   right-side positions chooses the best set of anchors. Gaps are processed
   recursively with an explicit work stack.
3. Ambiguous gaps that are small enough (`n × m ≤ 1_000_000`) fall back to a
   bounded dynamic-programming LCS. Larger ambiguous gaps are treated as a
   replacement block, which keeps worst-case time and memory predictable.
4. Matched pairs and gaps are paired into rows: `Equal`, `Replace`, `Delete`,
   `Insert`. Replacements get a word-level pass that tokenizes into words,
   punctuation and whitespace and runs the same bounded LCS over tokens.

Hunks are contiguous runs of non-equal rows. They drive the `1 / 8` navigation
counter and `F7` / `Shift+F7`.

### Why patience + bounded LCS?

Pure Myers diff is fast for typical edits but its trace can use a lot of memory
when two files are completely different. Patience handles reordered and moved
blocks well, and the bounded fallback avoids pathological cases. Real-world
source files diff quickly: the fixture suite compares two 2000-line files in
single-digit milliseconds.

## Merging

`merge::merge3` projects the changes of each side onto the base:

- A change is `base_start .. base_end` plus the replacement lines.
- Changes from both sides are sorted by base position.
- Overlapping changes are collected into a cluster. Two insertions at the same
  base offset also cluster because their order is ambiguous.
- A cluster touched by one side only is applied directly.
- If both sides produced exactly the same text, it is applied once.
- Otherwise the cluster becomes a `Conflict` holding `ours`, `base` and `theirs`.

`MergeResult::render` accepts one resolution per conflict (`Ours`, `Theirs`,
`Base`, `Both`, or `None` for conflict markers). The UI keeps a resolution
vector and writes the rendered result back to the working file when the user
saves.

## Applying changes

A file-to-file diff is editable. `diff::copy_hunk` takes the two line vectors
and a hunk and returns new vectors with the change block copied in the chosen
direction. The UI recomputes the diff, highlighting and hunk list from the new
text, tracks which side is dirty, and only writes a side when it has changed.
`Ctrl+S` or the toolbar **Save** button writes the dirty sides back to disk;
original line endings are preserved. Git snapshots and GitHub patches are
loaded through a text-only path and stay read-only, so arrows are hidden there.

## Folder comparison

`filesystem::compare_dirs` walks both trees, skipping a fixed ignore list, and
collects files by relative path. Equal sizes are confirmed with an FNV-1a
content hash for files under 8 MB; larger files fall back to size and timestamp.
Directories are not listed separately — their files communicate the difference.
Errors from unreadable entries are collected instead of aborting the scan.

## Git

`git.rs` shells out to the system `git` executable with argument vectors (never
a shell), `GIT_TERMINAL_PROMPT=0`, and `CREATE_NO_WINDOW` on Windows. This keeps
the workspace pure Rust and avoids a C toolchain, at the cost of requiring Git
to be installed for the Git tab. Read-only operations are implemented: status,
branches, log, blobs at revisions, commit file lists, and commit patches.

## GitHub

`github.rs` uses `ureq` with rustls. Tokens are resolved from the environment,
`gh auth token`, or `~/.cleave/token`. Calls are blocking but always executed on
GPUI's background executor; results are applied on the foreground thread. The
client handles pagination for pull request files and derives a single check
state from check runs plus commit statuses.

## UI

`CleaveApp` is a single GPUI entity with a `Mode` and four view states. GPUI's
`uniform_list` virtualizes long diffs, folder lists, pull request lists, changed
file lists and patches. Text fields are custom lightweight widgets (`ui.rs`)
that handle insertion, deletion, caret movement and paste without pulling in a
full editor.

The palette lives entirely in `theme.rs`. `ThemeMode` selects the dark or light
`Theme`, and every surface, border, syntax token and diff tint is read from that
struct, so switching themes only replaces the palette and repaints. Modal
backdrops come from the theme as well.

![Cleave logo](../assets/cleave.svg)

The logo is a **square CLEAVE wordmark**: six heavy, rounded block letters laid
out as CLE over AVE, in cream on a slate square over an orange field
(`assets/cleave.svg`). The typeface was customised in the
[LayByTheLake](https://laybythelake.com/editor/) font editor (a grid-based
"WizardWorks"-style system of on/off cells with configurable column and row
stops, corner radius and Y stretch). The six glyphs are stored as vector paths,
so the mark renders identically everywhere without fonts installed; the design
parameters and glyph paths are recorded in `assets/cleave-font.json`.
`assets/cleave.png` is the 512 px rendering used in the README,
`assets/cleave-dark.svg` is the cream on ink variant, and `assets/cleave.ico` is
the multi-size icon that `crates/cleave-app/build.rs` embeds into the Windows
executable through the `winresource` build dependency. The brand board lives in
`docs/brand.html` with its construction diagram in
`docs/brand/construction.svg`.

Display preferences (font size, line numbers, whitespace, syntax, tab width)
are read while rendering the virtualized rows; row height follows the configured
font size so diffs stay aligned. Wrapping switches from the uniform virtual list
to a variable-height column of rows, so each row is only as tall as its longest
wrapped side; syntax colours become `TextRun`s on a `StyledText` element. For
unwrapped wide lines a shared horizontal offset is applied to the code text only,
which keeps line numbers and copy arrows pinned; a custom scroll bar, page arrows
and track clicks update that offset. Wrapping pauses above 4,000 rows to protect
very large files. Both panes use a shared split ratio; the centre gutter starts a
typed GPUI drag and updates that ratio, and headers and rows use matching flex
growth so they resize together.

Preferences are stored as JSON in the user profile through `settings.rs` and
saved on every change.

Preferences and the shortcut reference are overlays inside the root view rather
than separate windows, which keeps the GPU surface count at one and makes them
work with the same keyboard focus model. The utility bar above the diff uses
small absolute popovers for Display, Encoding, Syntax and Go-to-line. A compact
application menu in the header holds file actions, view toggles, comparison
navigation and Help/About; Find adds a search bar that scans both sides of every
row and scrolls to matches. Forced encoding reloads decode the original bytes
again; Latin-1 is included for legacy files.

The platform window's should-close callback is intercepted. Unsaved sides open a
modal confirmation instead of closing; Save writes them, Close without Saving
discards them, and Cancel returns control. On any successful quit the last file
comparison paths and pane split are written to `session.json` (when the remember
box is checked); startup restores it only when no command-line paths were given.

Files opened from Git are marked as a **Git snapshot**: the path fields are
cleared because the two sides are revision blobs, not working-tree files.

Long-running work (GitHub connection, PR list, PR files and checks) runs on the
background executor and updates the entity through a weak handle. Nothing
network-bound runs on the UI thread.

## Testing

- `cargo test --workspace` covers the pure algorithms and parsers.
- `cargo run -p cleave-core --bin cleave-selftest` runs the headless end-to-end
  checks, including a temporary folder tree and (when available) the current
  Git repository.
- `--online` adds a live GitHub pull request listing.
- CI runs tests and the self-test on Windows.

## Limits

- Reading files is capped at 32 MB and folder hashing at 8 MB for content
  equality. Larger files are compared by size and timestamp.
- The merge implementation is line-based, like classic diff3. It does not
  understand syntax and will not auto-resolve semantic conflicts.
- Git support is read-only by design.

