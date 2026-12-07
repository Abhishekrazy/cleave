// SPDX-License-Identifier: GPL-3.0-or-later

//! Three-way merge built on the line diff.
//!
//! The merge follows the usual diff3 shape: changes from both sides are
//! projected onto the base, non-overlapping changes are applied, identical
//! changes are applied once, and everything else becomes a conflict that the
//! UI can resolve interactively.

use crate::diff::{DiffRow, RowKind, diff_rows};

/// A contiguous change on one side, expressed as a replacement of the base
/// lines `base_start..base_end`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub base_start: usize,
    pub base_end: usize,
    pub lines: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
}

#[derive(Clone, Debug)]
pub struct Conflict {
    pub ours: Vec<String>,
    pub base: Vec<String>,
    pub theirs: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Segment {
    Lines(Vec<String>),
    Conflict(Conflict),
}

#[derive(Clone, Debug, Default)]
pub struct MergeResult {
    pub segments: Vec<Segment>,
}

impl MergeResult {
    pub fn conflict_count(&self) -> usize {
        self.segments
            .iter()
            .filter(|s| matches!(s, Segment::Conflict(_)))
            .count()
    }

    pub fn is_clean(&self) -> bool {
        self.conflict_count() == 0
    }

    /// Flatten to text. `resolutions` supplies one entry per conflict (in
    /// order); `None` renders conflict markers around the three versions.
    pub fn render(&self, resolutions: &[Option<Resolution>]) -> String {
        let mut out = String::new();
        let mut conflict_index = 0;
        for segment in &self.segments {
            match segment {
                Segment::Lines(lines) => push_lines(&mut out, lines),
                Segment::Conflict(conflict) => {
                    let resolution = resolutions.get(conflict_index).copied().flatten();
                    conflict_index += 1;
                    match resolution {
                        Some(Resolution::Ours) => push_lines(&mut out, &conflict.ours),
                        Some(Resolution::Theirs) => push_lines(&mut out, &conflict.theirs),
                        Some(Resolution::Base) => push_lines(&mut out, &conflict.base),
                        Some(Resolution::Both) => {
                            push_lines(&mut out, &conflict.ours);
                            push_lines(&mut out, &conflict.theirs);
                        }
                        None => {
                            out.push_str("<<<<<<< OURS\n");
                            push_lines(&mut out, &conflict.ours);
                            out.push_str("=======\n");
                            push_lines(&mut out, &conflict.base);
                            out.push_str(">>>>>>> THEIRS\n");
                        }
                    }
                }
            }
        }
        out
    }

    /// Text of every conflict, in order.
    pub fn conflicts(&self) -> Vec<&Conflict> {
        self.segments
            .iter()
            .filter_map(|s| match s {
                Segment::Conflict(c) => Some(c),
                Segment::Lines(_) => None,
            })
            .collect()
    }

    /// Total number of lines in the merged result (without resolutions).
    pub fn line_count(&self) -> usize {
        self.segments
            .iter()
            .map(|s| match s {
                Segment::Lines(lines) => lines.len(),
                Segment::Conflict(c) => c.ours.len() + c.base.len() + c.theirs.len() + 3,
            })
            .sum()
    }
}

fn push_lines(out: &mut String, lines: &[String]) {
    for line in lines {
        out.push_str(line);
        out.push('\n');
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Ours,
    Theirs,
    Base,
    Both,
}

/// Extract the replacement changes of `side` relative to `base`.
pub fn side_changes(base: &[String], side: &[String]) -> Vec<Change> {
    let base_refs: Vec<&str> = base.iter().map(String::as_str).collect();
    let side_refs: Vec<&str> = side.iter().map(String::as_str).collect();
    let rows = diff_rows(&base_refs, &side_refs);
    changes_from_rows(&rows, side)
}

fn changes_from_rows(rows: &[DiffRow], side: &[String]) -> Vec<Change> {
    let mut changes: Vec<Change> = Vec::new();
    let mut index = 0;
    while index < rows.len() {
        if rows[index].kind == RowKind::Equal {
            index += 1;
            continue;
        }
        let start_row = index;
        let mut lines = Vec::new();
        while index < rows.len() && rows[index].kind != RowKind::Equal {
            if let Some(right) = rows[index].right {
                lines.push(side.get(right).cloned().unwrap_or_default());
            }
            index += 1;
        }
        let group = &rows[start_row..index];
        let base_indices: Vec<usize> = group.iter().filter_map(|r| r.left).collect();
        let base_start = base_indices.first().copied().unwrap_or_else(|| {
            // Insertion: the base cursor is the next base line after the
            // preceding rows. Derive it from the previous row when present.
            group
                .iter()
                .find_map(|r| r.left)
                .unwrap_or_else(|| previous_base_cursor(rows, start_row))
        });
        let base_end = base_indices.last().map(|i| i + 1).unwrap_or(base_start);
        // Merge adjacent changes that touch at an insertion point so the
        // renderer never emits two changes at the same base offset.
        if let Some(last) = changes.last_mut()
            && last.base_end == base_start
            && (last.base_start == last.base_end || base_start == base_end)
        {
            last.base_end = base_end;
            last.lines.extend(lines);
            continue;
        }
        changes.push(Change {
            base_start,
            base_end,
            lines,
        });
    }
    changes
}

fn previous_base_cursor(rows: &[DiffRow], before: usize) -> usize {
    rows[..before]
        .iter()
        .rev()
        .find_map(|r| r.left.map(|i| i + 1))
        .unwrap_or(0)
}

/// Merge three versions of a file.
pub fn merge3(base: &[String], ours: &[String], theirs: &[String]) -> MergeResult {
    let ours_changes = side_changes(base, ours);
    let theirs_changes = side_changes(base, theirs);
    let mut events: Vec<(Change, Side)> = ours_changes
        .into_iter()
        .map(|c| (c, Side::Ours))
        .chain(theirs_changes.into_iter().map(|c| (c, Side::Theirs)))
        .collect();
    events.sort_by(|a, b| {
        a.0.base_start
            .cmp(&b.0.base_start)
            .then(a.0.base_end.cmp(&b.0.base_end))
            .then((a.1 == Side::Ours).cmp(&(b.1 == Side::Ours)))
    });

    let mut result = MergeResult::default();
    let mut cursor = 0;
    let mut index = 0;
    while index < events.len() {
        let group_start = events[index].0.base_start;
        if group_start > cursor {
            result
                .segments
                .push(Segment::Lines(base[cursor..group_start].to_vec()));
        }
        // Collect a cluster: changes overlap, or two insertions land on the
        // same base offset.
        let mut group_end = events[index].0.base_end;
        let mut group = vec![index];
        index += 1;
        while index < events.len() {
            let next = &events[index].0;
            let overlaps = next.base_start < group_end;
            let same_insertion_point = next.base_start == group_start
                && next.base_end == next.base_start
                && group_end == group_start;
            if !overlaps && !same_insertion_point {
                break;
            }
            group_end = group_end.max(next.base_end);
            group.push(index);
            index += 1;
        }
        let mut ours_changes: Vec<Change> = Vec::new();
        let mut theirs_changes: Vec<Change> = Vec::new();
        for event_index in group {
            let (change, side) = &events[event_index];
            match side {
                Side::Ours => ours_changes.push(change.clone()),
                Side::Theirs => theirs_changes.push(change.clone()),
            }
        }
        let ours_text = (!ours_changes.is_empty())
            .then(|| render_side(base, &ours_changes, group_start, group_end));
        let theirs_text = (!theirs_changes.is_empty())
            .then(|| render_side(base, &theirs_changes, group_start, group_end));
        match (ours_text, theirs_text) {
            (Some(ours), None) => push_segment(&mut result, ours),
            (None, Some(theirs)) => push_segment(&mut result, theirs),
            (Some(ours), Some(theirs)) if ours == theirs => push_segment(&mut result, ours),
            (Some(ours), Some(theirs)) => result.segments.push(Segment::Conflict(Conflict {
                ours,
                base: base[group_start..group_end].to_vec(),
                theirs,
            })),
            (None, None) => {}
        }
        cursor = group_end;
    }
    if cursor < base.len() {
        result
            .segments
            .push(Segment::Lines(base[cursor..].to_vec()));
    }
    result
}

fn render_side(base: &[String], changes: &[Change], start: usize, end: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = start;
    for change in changes {
        let change_start = change.base_start.max(start);
        let change_end = change.base_end.min(end);
        if change_start > cursor {
            out.extend_from_slice(&base[cursor..change_start]);
        }
        if change.base_start >= start && change.base_end <= end {
            out.extend(change.lines.iter().cloned());
        }
        cursor = cursor.max(change_end);
    }
    if cursor < end {
        out.extend_from_slice(&base[cursor..end]);
    }
    out
}

fn push_segment(result: &mut MergeResult, lines: Vec<String>) {
    if let Some(Segment::Lines(last)) = result.segments.last_mut() {
        last.extend(lines);
    } else {
        result.segments.push(Segment::Lines(lines));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn identical_sides_produce_base() {
        let base = lines("a\nb\nc");
        let result = merge3(&base, &base.clone(), &base.clone());
        assert!(result.is_clean());
        assert_eq!(result.render(&[]), "a\nb\nc\n");
    }

    #[test]
    fn non_overlapping_changes_merge_cleanly() {
        let base = lines("a\nb\nc\nd");
        let ours = lines("a\nB\nc\nd");
        let theirs = lines("a\nb\nc\nD");
        let result = merge3(&base, &ours, &theirs);
        assert!(result.is_clean());
        assert_eq!(result.render(&[]), "a\nB\nc\nD\n");
    }

    #[test]
    fn identical_change_applied_once() {
        let base = lines("a\nb\nc");
        let ours = lines("a\nX\nc");
        let theirs = lines("a\nX\nc");
        let result = merge3(&base, &ours, &theirs);
        assert!(result.is_clean());
        assert_eq!(result.render(&[]), "a\nX\nc\n");
    }

    #[test]
    fn overlapping_change_is_a_conflict() {
        let base = lines("a\nb\nc");
        let ours = lines("a\nOURS\nc");
        let theirs = lines("a\nTHEIRS\nc");
        let result = merge3(&base, &ours, &theirs);
        assert_eq!(result.conflict_count(), 1);
        let conflict = result.conflicts()[0];
        assert_eq!(conflict.ours, lines("OURS"));
        assert_eq!(conflict.base, lines("b"));
        assert_eq!(conflict.theirs, lines("THEIRS"));

        let rendered = result.render(&[Some(Resolution::Ours)]);
        assert_eq!(rendered, "a\nOURS\nc\n");
        let rendered = result.render(&[Some(Resolution::Theirs)]);
        assert_eq!(rendered, "a\nTHEIRS\nc\n");
    }

    #[test]
    fn both_insertions_at_same_point_conflict() {
        let base = lines("a\nb");
        let ours = lines("a\nO\nb");
        let theirs = lines("a\nT\nb");
        let result = merge3(&base, &ours, &theirs);
        assert_eq!(result.conflict_count(), 1);
        assert_eq!(result.render(&[Some(Resolution::Both)]), "a\nO\nT\nb\n");
    }

    #[test]
    fn one_sided_insertion_merges() {
        let base = lines("a\nb");
        let ours = lines("a\nX\nb");
        let theirs = lines("a\nb");
        let result = merge3(&base, &ours, &theirs);
        assert!(result.is_clean());
        assert_eq!(result.render(&[]), "a\nX\nb\n");
    }

    #[test]
    fn deletion_vs_modification_conflicts() {
        let base = lines("a\nb\nc");
        let ours = lines("a\nc");
        let theirs = lines("a\nB\nc");
        let result = merge3(&base, &ours, &theirs);
        assert_eq!(result.conflict_count(), 1);
        let conflict = result.conflicts()[0];
        assert!(conflict.ours.is_empty());
        assert_eq!(conflict.theirs, lines("B"));
    }

    #[test]
    fn conflict_markers_rendered_without_resolution() {
        let base = lines("a\nb\nc");
        let ours = lines("a\nO\nc");
        let theirs = lines("a\nT\nc");
        let result = merge3(&base, &ours, &theirs);
        let text = result.render(&[]);
        assert!(text.contains("<<<<<<< OURS"));
        assert!(text.contains("======="));
        assert!(text.contains(">>>>>>> THEIRS"));
    }
}
