# Release notes

Cleave shows edits side by side, keeps unchanged context between them, and lets you copy a whole change in either direction with the arrow buttons in the middle gutter. Long prose lines like this one are intentionally wide so you can try both display modes: enable "Wrap long lines" to read every sentence without scrolling, or turn it off and use the horizontal scroll bar at the bottom of the diff.

- Directional arrows copy a change without editing the file on disk.
- Ctrl+S writes the edited side and preserves its encoding and line endings.
- F7 walks changes; Alt+arrow copies the current one.

## Review checklist

Read the left column, compare it with the right column, and copy the changes you want. The status strip shows the language, line count, encoding, syntax mode and current line. A horizontal scroll bar appears only when a line is wider than its pane.

The same comparison engine is used for files, folder entries, Git worktree changes, commit patches and GitHub pull request patches.
