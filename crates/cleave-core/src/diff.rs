// SPDX-License-Identifier: GPL-3.0-or-later

//! Line and word level diffing.
//!
//! The line matcher is a patience diff: it anchors on lines that are unique on
//! both sides, recurses into the gaps, and uses a bounded LCS table for small
//! ambiguous regions. This keeps quality high on source code while staying
//! linear-ish on large files.

use std::collections::HashMap;
use std::ops::Range;

/// How a single aligned row relates the two sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Equal,
    Replace,
    Delete,
    Insert,
}

/// One row of a side-by-side diff. Indices are zero based line numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffRow {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub kind: RowKind,
}

/// A contiguous run of changed rows, used for navigation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// First row (index into [`FileDiff::rows`]) of the change.
    pub row_start: usize,
    /// One past the last row of the change.
    pub row_end: usize,
    /// First left line touched (zero based), for display like `12-18`.
    pub left_start: usize,
    /// Number of left lines in the change.
    pub left_len: usize,
    /// First right line touched (zero based).
    pub right_start: usize,
    /// Number of right lines in the change.
    pub right_len: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffStats {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
}

impl DiffStats {
    pub fn is_empty(&self) -> bool {
        self.added == 0 && self.removed == 0 && self.modified == 0
    }

    pub fn changed(&self) -> usize {
        self.added + self.removed + self.modified
    }
}

/// Direction in which a change block can be copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyDirection {
    LeftToRight,
    RightToLeft,
}

/// Copy one change block from one side to the other.
///
/// The hunk ranges come from a [`FileDiff`] over the same line vectors. The
/// untouched parts of both files are preserved, so a sequence of copies behaves
/// like resolving changes in a merge tool.
pub fn copy_hunk(
    left: &[String],
    right: &[String],
    hunk: &Hunk,
    direction: CopyDirection,
) -> (Vec<String>, Vec<String>) {
    let mut left = left.to_vec();
    let mut right = right.to_vec();
    let left_start = hunk.left_start.min(left.len());
    let left_end = (hunk.left_start + hunk.left_len).min(left.len());
    let right_start = hunk.right_start.min(right.len());
    let right_end = (hunk.right_start + hunk.right_len).min(right.len());
    match direction {
        CopyDirection::LeftToRight => {
            let block: Vec<String> = left[left_start..left_end].to_vec();
            right.splice(right_start..right_end, block);
        }
        CopyDirection::RightToLeft => {
            let block: Vec<String> = right[right_start..right_end].to_vec();
            left.splice(left_start..left_end, block);
        }
    }
    (left, right)
}

/// Which whitespace differences should be ignored while matching lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhitespaceMode {
    #[default]
    Exact,
    IgnoreTrailing,
    IgnoreAll,
}

/// Result of diffing two blocks of text.
#[derive(Clone, Debug, Default)]
pub struct FileDiff {
    pub left_lines: Vec<String>,
    pub right_lines: Vec<String>,
    pub rows: Vec<DiffRow>,
    pub hunks: Vec<Hunk>,
    pub stats: DiffStats,
    pub left_ends_with_newline: bool,
    pub right_ends_with_newline: bool,
}

pub type WordSpans = (Vec<Range<usize>>, Vec<Range<usize>>);

impl FileDiff {
    /// Compute a diff between two strings, splitting them into display lines.
    pub fn new(left: &str, right: &str) -> Self {
        Self::new_with_whitespace(left, right, WhitespaceMode::Exact)
    }

    /// Compute a diff where whitespace-only differences can be ignored.
    pub fn new_with_whitespace(left: &str, right: &str, mode: WhitespaceMode) -> Self {
        let (left_lines, left_ends_with_newline) = split_lines(left);
        let (right_lines, right_ends_with_newline) = split_lines(right);
        let left_keys: Vec<String> = left_lines
            .iter()
            .map(|line| normalize_line(line, mode))
            .collect();
        let right_keys: Vec<String> = right_lines
            .iter()
            .map(|line| normalize_line(line, mode))
            .collect();
        let left_refs: Vec<&str> = left_keys.iter().map(String::as_str).collect();
        let right_refs: Vec<&str> = right_keys.iter().map(String::as_str).collect();
        let rows = diff_rows(&left_refs, &right_refs);
        let stats = stats_for(&rows);
        let hunks = hunks_for(&rows);
        Self {
            left_lines,
            right_lines,
            rows,
            hunks,
            stats,
            left_ends_with_newline,
            right_ends_with_newline,
        }
    }

    pub fn is_identical(&self) -> bool {
        self.stats.is_empty()
    }

    /// Word level highlight spans for a replaced row. Returns `(left, right)`
    /// byte ranges within the two line strings.
    pub fn word_highlights(&self, row: usize) -> Option<WordSpans> {
        let row = self.rows.get(row)?;
        if row.kind != RowKind::Replace {
            return None;
        }
        let left = self.left_lines.get(row.left?)?;
        let right = self.right_lines.get(row.right?)?;
        Some(word_diff(left, right))
    }
}

/// Split text into lines without a trailing empty line. Returns the line list
/// and whether the original text ended with a line break.
pub fn split_lines(text: &str) -> (Vec<String>, bool) {
    if text.is_empty() {
        return (Vec::new(), false);
    }
    let ends_with_newline = text.ends_with('\n');
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    if ends_with_newline {
        lines.pop();
    }
    (lines, ends_with_newline)
}

fn normalize_line(line: &str, mode: WhitespaceMode) -> String {
    match mode {
        WhitespaceMode::Exact => line.to_string(),
        WhitespaceMode::IgnoreTrailing => line.trim_end().to_string(),
        WhitespaceMode::IgnoreAll => line.chars().filter(|ch| !ch.is_whitespace()).collect(),
    }
}

fn stats_for(rows: &[DiffRow]) -> DiffStats {
    let mut stats = DiffStats::default();
    for row in rows {
        match row.kind {
            RowKind::Equal => {}
            RowKind::Replace => stats.modified += 1,
            RowKind::Delete => stats.removed += 1,
            RowKind::Insert => stats.added += 1,
        }
    }
    stats
}

fn hunks_for(rows: &[DiffRow]) -> Vec<Hunk> {
    let mut hunks = Vec::new();
    let mut i = 0;
    let mut left_cursor = 0;
    let mut right_cursor = 0;
    while i < rows.len() {
        if rows[i].kind == RowKind::Equal {
            if let Some(left) = rows[i].left {
                left_cursor = left + 1;
            }
            if let Some(right) = rows[i].right {
                right_cursor = right + 1;
            }
            i += 1;
            continue;
        }
        let start = i;
        let mut left_len = 0;
        let mut right_len = 0;
        let mut left_start = None;
        let mut right_start = None;
        let left_insert_at = left_cursor;
        let right_insert_at = right_cursor;
        while i < rows.len() && rows[i].kind != RowKind::Equal {
            if let Some(l) = rows[i].left {
                left_start.get_or_insert(l);
                left_len += 1;
                left_cursor = l + 1;
            }
            if let Some(r) = rows[i].right {
                right_start.get_or_insert(r);
                right_len += 1;
                right_cursor = r + 1;
            }
            i += 1;
        }
        hunks.push(Hunk {
            row_start: start,
            row_end: i,
            left_start: left_start.unwrap_or(left_insert_at),
            left_len,
            right_start: right_start.unwrap_or(right_insert_at),
            right_len,
        });
    }
    hunks
}

fn push_gap_rows(
    rows: &mut Vec<DiffRow>,
    a_start: usize,
    a_end: usize,
    b_start: usize,
    b_end: usize,
) {
    let mut i = a_start;
    let mut j = b_start;
    while i < a_end && j < b_end {
        rows.push(DiffRow {
            left: Some(i),
            right: Some(j),
            kind: RowKind::Replace,
        });
        i += 1;
        j += 1;
    }
    while i < a_end {
        rows.push(DiffRow {
            left: Some(i),
            right: None,
            kind: RowKind::Delete,
        });
        i += 1;
    }
    while j < b_end {
        rows.push(DiffRow {
            left: None,
            right: Some(j),
            kind: RowKind::Insert,
        });
        j += 1;
    }
}

/// Compute aligned rows for two line slices.
pub fn diff_rows(left: &[&str], right: &[&str]) -> Vec<DiffRow> {
    let matches = match_lines(left, right);
    let mut rows = Vec::with_capacity(left.len().max(right.len()));
    let mut i = 0;
    let mut j = 0;
    for &(mi, mj) in &matches {
        debug_assert!(mi >= i && mj >= j);
        push_gap_rows(&mut rows, i, mi, j, mj);
        rows.push(DiffRow {
            left: Some(mi),
            right: Some(mj),
            kind: RowKind::Equal,
        });
        i = mi + 1;
        j = mj + 1;
    }
    push_gap_rows(&mut rows, i, left.len(), j, right.len());
    rows
}

/// Matched line pairs `(left_index, right_index)` in increasing order.
pub fn match_lines(left: &[&str], right: &[&str]) -> Vec<(usize, usize)> {
    let mut matches = Vec::new();
    let mut stack = vec![(0usize, left.len(), 0usize, right.len())];
    while let Some((mut a0, mut a1, mut b0, mut b1)) = stack.pop() {
        while a0 < a1 && b0 < b1 && left[a0] == right[b0] {
            matches.push((a0, b0));
            a0 += 1;
            b0 += 1;
        }
        while a0 < a1 && b0 < b1 && left[a1 - 1] == right[b1 - 1] {
            a1 -= 1;
            b1 -= 1;
            matches.push((a1, b1));
        }
        if a0 >= a1 || b0 >= b1 {
            continue;
        }
        let anchors = patience_anchors(&left[a0..a1], &right[b0..b1]);
        if anchors.is_empty() {
            let dp_limit = 1_000_000usize;
            let n = a1 - a0;
            let m = b1 - b0;
            if n.saturating_mul(m) <= dp_limit {
                for (di, dj) in lcs_matches(&left[a0..a1], &right[b0..b1]) {
                    matches.push((a0 + di, b0 + dj));
                }
            }
            continue;
        }
        let mut pa = a0;
        let mut pb = b0;
        for (anchor_a, anchor_b) in anchors {
            let ai = a0 + anchor_a;
            let bi = b0 + anchor_b;
            stack.push((pa, ai, pb, bi));
            matches.push((ai, bi));
            pa = ai + 1;
            pb = bi + 1;
        }
        stack.push((pa, a1, pb, b1));
    }
    matches.sort_unstable();
    matches.dedup();
    matches
}

/// Unique-line anchors with a longest increasing subsequence over the right side.
fn patience_anchors(left: &[&str], right: &[&str]) -> Vec<(usize, usize)> {
    let mut left_counts: HashMap<&str, (usize, usize)> = HashMap::with_capacity(left.len());
    for (i, line) in left.iter().enumerate() {
        let entry = left_counts.entry(line).or_insert((0, i));
        entry.0 += 1;
    }
    let mut right_counts: HashMap<&str, (usize, usize)> = HashMap::with_capacity(right.len());
    for (j, line) in right.iter().enumerate() {
        let entry = right_counts.entry(line).or_insert((0, j));
        entry.0 += 1;
    }
    let mut candidates = Vec::new();
    for (i, line) in left.iter().enumerate() {
        if left_counts.get(line).map(|(c, _)| *c) == Some(1)
            && let Some((1, j)) = right_counts.get(line)
        {
            candidates.push((i, *j));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    // Longest increasing subsequence of the right index.
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; candidates.len()];
    for (idx, (_, b)) in candidates.iter().enumerate() {
        let pos = tails.partition_point(|&t| candidates[t].1 < *b);
        if pos > 0 {
            prev[idx] = Some(tails[pos - 1]);
        }
        if pos == tails.len() {
            tails.push(idx);
        } else {
            tails[pos] = idx;
        }
    }
    let mut chain = Vec::with_capacity(tails.len());
    let mut cursor = tails.last().copied();
    while let Some(idx) = cursor {
        chain.push(candidates[idx]);
        cursor = prev[idx];
    }
    chain.reverse();
    chain
}

/// Bounded dynamic-programming LCS. Only call for reasonably small slices.
fn lcs_matches(left: &[&str], right: &[&str]) -> Vec<(usize, usize)> {
    let n = left.len();
    let m = right.len();
    if n == 0 || m == 0 {
        return Vec::new();
    }
    let width = m + 1;
    let mut table = vec![0u32; (n + 1) * width];
    for i in 1..=n {
        for j in 1..=m {
            table[i * width + j] = if left[i - 1] == right[j - 1] {
                table[(i - 1) * width + (j - 1)] + 1
            } else {
                table[(i - 1) * width + j].max(table[i * width + (j - 1)])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        if left[i - 1] == right[j - 1] {
            out.push((i - 1, j - 1));
            i -= 1;
            j -= 1;
        } else if table[(i - 1) * width + j] >= table[i * width + (j - 1)] {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    out.reverse();
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Token {
    start: usize,
    end: usize,
    text: String,
}

fn tokenize(line: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = line[i..].chars().next().unwrap();
        let len = ch.len_utf8();
        let next = i + len;
        let kind_start = i;
        if ch.is_alphanumeric() || ch == '_' {
            let mut j = next;
            while j < bytes.len() {
                let c = line[j..].chars().next().unwrap();
                if c.is_alphanumeric() || c == '_' {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            tokens.push(Token {
                start: kind_start,
                end: j,
                text: line[kind_start..j].to_string(),
            });
            i = j;
        } else if ch.is_whitespace() {
            let mut j = next;
            while j < bytes.len() {
                let c = line[j..].chars().next().unwrap();
                if c.is_whitespace() {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            tokens.push(Token {
                start: kind_start,
                end: j,
                text: line[kind_start..j].to_string(),
            });
            i = j;
        } else {
            // Punctuation characters are individual tokens so that a changed
            // comma does not light up a whole expression.
            tokens.push(Token {
                start: kind_start,
                end: next,
                text: ch.to_string(),
            });
            i = next;
        }
    }
    tokens
}

fn merge_ranges(ranges: &mut Vec<Range<usize>>) {
    if ranges.len() < 2 {
        return;
    }
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges.drain(..) {
        if let Some(last) = merged.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
            continue;
        }
        merged.push(range);
    }
    *ranges = merged;
}

/// Word level differences between two lines as byte ranges.
pub fn word_diff(left: &str, right: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let left_tokens = tokenize(left);
    let right_tokens = tokenize(right);
    let n = left_tokens.len();
    let m = right_tokens.len();
    if n.saturating_mul(m) > 640_000 {
        return char_fallback(left, right);
    }
    let width = m + 1;
    let mut table = vec![0u32; (n + 1) * width];
    for i in 1..=n {
        for j in 1..=m {
            table[i * width + j] = if left_tokens[i - 1].text == right_tokens[j - 1].text {
                table[(i - 1) * width + (j - 1)] + 1
            } else {
                table[(i - 1) * width + j].max(table[i * width + (j - 1)])
            };
        }
    }
    let mut left_changed = Vec::new();
    let mut right_changed = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0
            && j > 0
            && left_tokens[i - 1].text == right_tokens[j - 1].text
            && table[i * width + j] == table[(i - 1) * width + (j - 1)] + 1
        {
            i -= 1;
            j -= 1;
        } else if j > 0 && (i == 0 || table[i * width + (j - 1)] >= table[(i - 1) * width + j]) {
            let t = &right_tokens[j - 1];
            right_changed.push(t.start..t.end);
            j -= 1;
        } else {
            let t = &left_tokens[i - 1];
            left_changed.push(t.start..t.end);
            i -= 1;
        }
    }
    merge_ranges(&mut left_changed);
    merge_ranges(&mut right_changed);
    (left_changed, right_changed)
}

fn char_fallback(left: &str, right: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let left_bytes = left.as_bytes();
    let right_bytes = right.as_bytes();
    let mut prefix = 0;
    while prefix < left_bytes.len()
        && prefix < right_bytes.len()
        && left_bytes[prefix] == right_bytes[prefix]
        && left.is_char_boundary(prefix + 1)
        && right.is_char_boundary(prefix + 1)
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < left_bytes.len().saturating_sub(prefix)
        && suffix < right_bytes.len().saturating_sub(prefix)
        && left_bytes[left_bytes.len() - 1 - suffix] == right_bytes[right_bytes.len() - 1 - suffix]
        && left.is_char_boundary(left_bytes.len() - suffix - 1)
        && right.is_char_boundary(right_bytes.len() - suffix - 1)
    {
        suffix += 1;
    }
    let left_range = prefix..left.len() - suffix;
    let right_range = prefix..right.len() - suffix;
    (
        if left_range.is_empty() {
            Vec::new()
        } else {
            vec![left_range]
        },
        if right_range.is_empty() {
            Vec::new()
        } else {
            vec![right_range]
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn _kinds(diff: &FileDiff) -> Vec<RowKind> {
        diff.rows.iter().map(|r| r.kind).collect()
    }

    #[test]
    fn identical_text_has_no_changes() {
        let diff = FileDiff::new("a\nb\nc\n", "a\nb\nc\n");
        assert!(diff.is_identical());
        assert_eq!(diff.rows.len(), 3);
    }

    #[test]
    fn simple_replacement() {
        let diff = FileDiff::new("a\nb\nc\n", "a\nB\nc\n");
        assert_eq!(diff.stats.modified, 1);
        assert_eq!(diff.stats.added, 0);
        assert_eq!(diff.stats.removed, 0);
        assert_eq!(diff.hunks.len(), 1);
        assert_eq!(diff.rows[1].kind, RowKind::Replace);
        assert_eq!(diff.rows[1].left, Some(1));
        assert_eq!(diff.rows[1].right, Some(1));
    }

    #[test]
    fn insert_and_delete() {
        let diff = FileDiff::new("a\nc\n", "a\nb\nc\n");
        assert_eq!(diff.stats.added, 1);
        assert_eq!(diff.hunks.len(), 1);
        assert_eq!(diff.hunks[0].right_len, 1);
        assert_eq!(diff.hunks[0].left_len, 0);

        let diff = FileDiff::new("a\nb\nc\n", "a\nc\n");
        assert_eq!(diff.stats.removed, 1);
        assert_eq!(diff.hunks[0].left_len, 1);
    }

    #[test]
    fn reordered_unique_lines_anchor() {
        let left = "fn a() {}\nfn b() {}\nfn c() {}\n";
        let right = "fn a() {}\nfn c() {}\n";
        let diff = FileDiff::new(left, right);
        assert_eq!(diff.stats.removed, 1);
        assert_eq!(
            diff.rows
                .iter()
                .filter(|r| r.kind == RowKind::Equal)
                .count(),
            2
        );
    }

    #[test]
    fn empty_files() {
        let diff = FileDiff::new("", "");
        assert!(diff.is_identical());
        assert!(diff.rows.is_empty());
        let diff = FileDiff::new("", "x\n");
        assert_eq!(diff.stats.added, 1);
        assert_eq!(diff.left_lines.len(), 0);
    }

    #[test]
    fn crlf_is_normalized() {
        let diff = FileDiff::new("a\r\nb\r\n", "a\nb\n");
        assert!(diff.is_identical());
    }

    #[test]
    fn hunk_navigation_skips_equal_rows() {
        let left = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let right = "1\n2\nX\n4\n5\n6\n7\n8\n";
        let diff = FileDiff::new(left, right);
        assert_eq!(diff.hunks.len(), 1);
        assert_eq!(diff.hunks[0].row_start, 2);
        assert_eq!(diff.hunks[0].row_end, 3);
    }

    #[test]
    fn word_diff_marks_only_changed_words() {
        let (left, right) = word_diff("let value = compute(a, b);", "let value = compute(a, c);");
        assert!(!left.is_empty());
        assert!(!right.is_empty());
        let l: Vec<&str> = left
            .iter()
            .map(|r| &"let value = compute(a, b);"[r.clone()])
            .collect();
        assert_eq!(l, vec!["b"]);
    }

    #[test]
    fn word_diff_handles_unicode_boundaries() {
        let (left, right) = word_diff("héllo world", "héllo there");
        for range in left.iter().chain(right.iter()) {
            assert!("héllo world".is_char_boundary(range.start));
        }
    }

    #[test]
    fn large_diff_terminates_and_is_aligned() {
        let left: String = (0..2000).map(|i| format!("line {i}\n")).collect();
        let right: String = (0..2000)
            .map(|i| {
                if i % 97 == 0 {
                    format!("changed {i}\n")
                } else {
                    format!("line {i}\n")
                }
            })
            .collect();
        let diff = FileDiff::new(&left, &right);
        assert_eq!(diff.left_lines.len(), 2000);
        assert_eq!(diff.right_lines.len(), 2000);
        assert!(diff.stats.modified > 10);
        assert!(!diff.hunks.is_empty());
    }

    #[test]
    fn ignores_trailing_and_all_whitespace_when_requested() {
        let trailing = FileDiff::new_with_whitespace(
            "let a = 1;   \nkeep \n",
            "let a = 1;\nkeep\n",
            WhitespaceMode::IgnoreTrailing,
        );
        assert!(trailing.is_identical());

        let all =
            FileDiff::new_with_whitespace("let a = 1;\n", "let a=1;\n", WhitespaceMode::IgnoreAll);
        assert!(all.is_identical());

        let exact = FileDiff::new("let a = 1;\n", "let a=1;\n");
        assert_eq!(exact.stats.modified, 1);
    }

    #[test]
    fn copies_a_replacement_in_both_directions() {
        let diff = FileDiff::new("a\nB\nc\n", "a\nX\nc\n");
        let hunk = &diff.hunks[0];
        let (_, right) = copy_hunk(
            &diff.left_lines,
            &diff.right_lines,
            hunk,
            CopyDirection::LeftToRight,
        );
        assert_eq!(right, vec!["a", "B", "c"]);
        let (left, right) = copy_hunk(
            &diff.left_lines,
            &diff.right_lines,
            hunk,
            CopyDirection::RightToLeft,
        );
        assert_eq!(left, vec!["a", "X", "c"]);
        assert_eq!(right, vec!["a", "X", "c"]);
    }

    #[test]
    fn copies_insertions_and_deletions() {
        let diff = FileDiff::new("a\nc\n", "a\nb\nc\n");
        assert_eq!(diff.hunks[0].left_start, 1);
        assert_eq!(diff.hunks[0].right_start, 1);
        let (left, right) = copy_hunk(
            &diff.left_lines,
            &diff.right_lines,
            &diff.hunks[0],
            CopyDirection::RightToLeft,
        );
        assert_eq!(left, vec!["a", "b", "c"]);
        assert_eq!(right, vec!["a", "b", "c"]);

        let diff = FileDiff::new("a\nb\nc\n", "a\nc\n");
        assert_eq!(diff.hunks[0].right_start, 1);
        let (_, right) = copy_hunk(
            &diff.left_lines,
            &diff.right_lines,
            &diff.hunks[0],
            CopyDirection::LeftToRight,
        );
        assert_eq!(right, vec!["a", "b", "c"]);
    }
}
