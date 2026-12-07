// SPDX-License-Identifier: GPL-3.0-or-later

//! Regression coverage for real-world files: the patience anchors inside a
//! trimmed region must be offset back into the parent range.

use cleave_core::diff::{FileDiff, RowKind};

#[test]
fn realistic_rust_files_align() {
    let left = include_str!("fixtures/inventory_left.rs");
    let right = include_str!("fixtures/inventory_right.rs");
    let diff = FileDiff::new(left, right);
    assert!(!diff.is_identical());
    assert!(!diff.hunks.is_empty());
    assert!(diff.left_lines.len() > 40);
    assert!(diff.right_lines.len() > 40);
    assert!(diff.rows.iter().any(|row| row.kind == RowKind::Equal));
    assert!(diff.stats.changed() > 5);
    // Every row index must be inside the respective file.
    for row in &diff.rows {
        if let Some(index) = row.left {
            assert!(index < diff.left_lines.len());
        }
        if let Some(index) = row.right {
            assert!(index < diff.right_lines.len());
        }
    }
}

#[test]
fn merge_of_realistic_variants_is_stable() {
    let base = include_str!("fixtures/inventory_left.rs");
    let theirs = include_str!("fixtures/inventory_right.rs");
    let (base_lines, _) = cleave_core::diff::split_lines(base);
    let (theirs_lines, _) = cleave_core::diff::split_lines(theirs);
    // Ours is the base with one independent change.
    let mut ours_lines = base_lines.clone();
    ours_lines.push("// appended by ours".to_string());
    let result = cleave_core::merge::merge3(&base_lines, &ours_lines, &theirs_lines);
    let rendered = result.render(&[]);
    assert!(rendered.contains("// appended by ours"));
}
