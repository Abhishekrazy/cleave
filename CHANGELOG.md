# Changelog

All notable changes to Cleave are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/spec/v2.0.0.html).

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

[0.1.0]: https://github.com/Abhishekrazy/cleave/releases/tag/v0.1.0
