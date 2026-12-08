// SPDX-License-Identifier: GPL-3.0-or-later

//! Recursive directory comparison.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::text::{file_hash, format_bytes, read_text};

/// File names that are skipped at any depth by default.
pub const DEFAULT_IGNORES: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "__pycache__",
    ".DS_Store",
    "Thumbs.db",
    ".pytest_cache",
    ".mypy_cache",
];

#[derive(Clone, Debug, Default)]
pub struct CompareOptions {
    /// Extra name patterns to skip, on top of [`DEFAULT_IGNORES`].
    /// Wildcards `*` and `?` are supported.
    pub ignore: Vec<String>,
    /// Skip symbolic links entirely instead of comparing their targets.
    pub ignore_symlinks: bool,
    /// Compare by size and modification time only (no content hashing).
    pub shallow: bool,
    /// Apply the built-in ignore list (`.git`, `target`, …). Applications that
    /// manage their own filter list can turn this off.
    pub use_default_ignores: bool,
    /// Files bigger than this are compared by size and timestamp only.
    pub hash_limit: u64,
    /// Maximum directory depth (0 = unlimited).
    pub max_depth: usize,
}

impl CompareOptions {
    pub fn new() -> Self {
        Self {
            ignore: Vec::new(),
            ignore_symlinks: false,
            shallow: false,
            use_default_ignores: true,
            hash_limit: 8 * 1024 * 1024,
            max_depth: 0,
        }
    }

    fn is_ignored(&self, name: &str) -> bool {
        (self.use_default_ignores
            && DEFAULT_IGNORES
                .iter()
                .any(|pattern| wildcard_match(pattern, name)))
            || self
                .ignore
                .iter()
                .any(|pattern| wildcard_match(pattern, name))
    }
}

/// Case-insensitive wildcard matching for file names. `*` matches any run of
/// characters and `?` matches exactly one character.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_text = 0usize;
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || eq_fold(pattern[p], text[t])) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            star_text = t;
            p += 1;
        } else if let Some(star_pos) = star {
            p = star_pos + 1;
            star_text += 1;
            t = star_text;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

fn eq_fold(a: char, b: char) -> bool {
    a.eq_ignore_ascii_case(&b)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Clone, Debug)]
pub struct FileInfo {
    pub kind: EntryKind,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub link_target: Option<PathBuf>,
}

impl FileInfo {
    pub fn size_label(&self) -> String {
        match self.kind {
            EntryKind::Dir => "dir".to_string(),
            EntryKind::Symlink => "link".to_string(),
            EntryKind::Other => "other".to_string(),
            EntryKind::File => format_bytes(self.size),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryStatus {
    Same,
    Modified,
    LeftOnly,
    RightOnly,
    TypeChanged,
    Error,
}

impl EntryStatus {
    pub fn label(&self) -> &'static str {
        match self {
            EntryStatus::Same => "same",
            EntryStatus::Modified => "modified",
            EntryStatus::LeftOnly => "left only",
            EntryStatus::RightOnly => "right only",
            EntryStatus::TypeChanged => "type changed",
            EntryStatus::Error => "error",
        }
    }

    pub fn is_difference(&self) -> bool {
        !matches!(self, EntryStatus::Same)
    }

    pub fn tag(&self) -> &'static str {
        match self {
            EntryStatus::Same => "=",
            EntryStatus::Modified => "M",
            EntryStatus::LeftOnly => "L",
            EntryStatus::RightOnly => "R",
            EntryStatus::TypeChanged => "T",
            EntryStatus::Error => "!",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DirEntryDiff {
    /// Path relative to the comparison roots, with platform separators.
    pub rel: PathBuf,
    /// Display form, always with `/` separators.
    pub display: String,
    pub left: Option<FileInfo>,
    pub right: Option<FileInfo>,
    pub status: EntryStatus,
    pub detail: Option<String>,
}

impl DirEntryDiff {
    pub fn file_name(&self) -> String {
        self.rel
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.display.clone())
    }

    pub fn parent(&self) -> String {
        self.display
            .rsplit_once('/')
            .map(|(parent, _)| parent.to_string())
            .unwrap_or_default()
    }

    pub fn is_dir(&self) -> bool {
        [self.left.as_ref(), self.right.as_ref()]
            .into_iter()
            .flatten()
            .any(|info| info.kind == EntryKind::Dir)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirStats {
    pub same: usize,
    pub modified: usize,
    pub left_only: usize,
    pub right_only: usize,
    pub type_changed: usize,
    pub errors: usize,
    pub total: usize,
}

impl DirStats {
    pub fn differences(&self) -> usize {
        self.total - self.same
    }
}

#[derive(Clone, Debug, Default)]
pub struct DirComparison {
    pub left_root: PathBuf,
    pub right_root: PathBuf,
    pub entries: Vec<DirEntryDiff>,
    pub stats: DirStats,
    pub errors: Vec<String>,
}

impl DirComparison {
    pub fn filtered<'a>(&'a self, needle: &str, only_differences: bool) -> Vec<&'a DirEntryDiff> {
        let needle = needle.to_lowercase();
        self.entries
            .iter()
            .filter(|entry| {
                if only_differences && !entry.status.is_difference() {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                entry.display.to_lowercase().contains(&needle)
            })
            .collect()
    }
}

/// Compare two directories recursively.
pub fn compare_dirs(
    left: &Path,
    right: &Path,
    options: &CompareOptions,
) -> io::Result<DirComparison> {
    if !left.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("left path does not exist: {}", left.display()),
        ));
    }
    if !right.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("right path does not exist: {}", right.display()),
        ));
    }
    if !left.is_dir() || !right.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "both paths must be directories for a folder comparison",
        ));
    }
    let mut left_entries = BTreeMap::new();
    let mut right_entries = BTreeMap::new();
    let mut errors = Vec::new();
    walk(
        left,
        left,
        options,
        0,
        &mut left_entries,
        &mut errors,
        "left",
    )?;
    walk(
        right,
        right,
        options,
        0,
        &mut right_entries,
        &mut errors,
        "right",
    )?;

    let mut keys: Vec<PathBuf> = left_entries
        .keys()
        .chain(right_entries.keys())
        .cloned()
        .collect();
    keys.sort();
    keys.dedup();

    let mut entries = Vec::with_capacity(keys.len());
    let mut stats = DirStats::default();
    for rel in keys {
        let left_info = left_entries.get(&rel).cloned();
        let right_info = right_entries.get(&rel).cloned();
        let (status, detail) = classify(
            left.join(&rel),
            right.join(&rel),
            left_info.as_ref(),
            right_info.as_ref(),
            options,
        );
        let display = rel.to_string_lossy().replace('\\', "/");
        stats.total += 1;
        match status {
            EntryStatus::Same => stats.same += 1,
            EntryStatus::Modified => stats.modified += 1,
            EntryStatus::LeftOnly => stats.left_only += 1,
            EntryStatus::RightOnly => stats.right_only += 1,
            EntryStatus::TypeChanged => stats.type_changed += 1,
            EntryStatus::Error => stats.errors += 1,
        }
        entries.push(DirEntryDiff {
            rel,
            display,
            left: left_info,
            right: right_info,
            status,
            detail,
        });
    }
    Ok(DirComparison {
        left_root: left.to_path_buf(),
        right_root: right.to_path_buf(),
        entries,
        stats,
        errors,
    })
}

fn walk(
    root: &Path,
    dir: &Path,
    options: &CompareOptions,
    depth: usize,
    out: &mut BTreeMap<PathBuf, FileInfo>,
    errors: &mut Vec<String>,
    side: &str,
) -> io::Result<()> {
    if options.max_depth > 0 && depth > options.max_depth {
        return Ok(());
    }
    let read_dir = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(error) => {
            errors.push(format!("{}: {}: {}", side, dir.display(), error));
            return Ok(());
        }
    };
    let mut children: Vec<_> = read_dir.filter_map(Result::ok).collect();
    children.sort_by_key(|entry| entry.file_name());
    for child in children {
        let name = child.file_name();
        let name = name.to_string_lossy();
        if options.is_ignored(&name) {
            continue;
        }
        let path = child.path();
        let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                errors.push(format!("{}: {}: {}", side, path.display(), error));
                continue;
            }
        };
        let file_type = metadata.file_type();
        let kind = if file_type.is_symlink() {
            EntryKind::Symlink
        } else if file_type.is_dir() {
            EntryKind::Dir
        } else if file_type.is_file() {
            EntryKind::File
        } else {
            EntryKind::Other
        };
        if kind == EntryKind::Symlink && options.ignore_symlinks {
            continue;
        }
        let link_target = if kind == EntryKind::Symlink {
            fs::read_link(&path).ok()
        } else {
            None
        };
        // Directories themselves are not listed: the file list already
        // conveys their contents, and a directory status would duplicate it.
        if kind != EntryKind::Dir {
            out.insert(
                rel.clone(),
                FileInfo {
                    kind,
                    size: metadata.len(),
                    modified: metadata.modified().ok(),
                    link_target,
                },
            );
        }
        if kind == EntryKind::Dir {
            walk(root, &path, options, depth + 1, out, errors, side)?;
        }
    }
    Ok(())
}

fn classify(
    left_path: PathBuf,
    right_path: PathBuf,
    left: Option<&FileInfo>,
    right: Option<&FileInfo>,
    options: &CompareOptions,
) -> (EntryStatus, Option<String>) {
    match (left, right) {
        (Some(l), Some(r)) => {
            if l.kind != r.kind {
                return (
                    EntryStatus::TypeChanged,
                    Some(format!("{} vs {}", kind_label(l.kind), kind_label(r.kind))),
                );
            }
            if l.kind == EntryKind::Dir {
                return (EntryStatus::Same, None);
            }
            if l.kind == EntryKind::Symlink {
                return if l.link_target == r.link_target {
                    (EntryStatus::Same, None)
                } else {
                    (
                        EntryStatus::Modified,
                        Some("link target changed".to_string()),
                    )
                };
            }
            if options.shallow {
                return if l.size == r.size && l.modified == r.modified {
                    (EntryStatus::Same, Some("shallow".to_string()))
                } else {
                    (
                        EntryStatus::Modified,
                        Some("size or time changed".to_string()),
                    )
                };
            }
            if l.size != r.size {
                return (
                    EntryStatus::Modified,
                    Some(format!(
                        "{} → {}",
                        format_bytes(l.size),
                        format_bytes(r.size)
                    )),
                );
            }
            if l.size > options.hash_limit {
                return if l.modified == r.modified {
                    (
                        EntryStatus::Same,
                        Some("compared by size and time".to_string()),
                    )
                } else {
                    (EntryStatus::Modified, Some("large file".to_string()))
                };
            }
            match (file_hash(&left_path), file_hash(&right_path)) {
                (Some(a), Some(b)) => {
                    if a == b {
                        (EntryStatus::Same, None)
                    } else {
                        (EntryStatus::Modified, Some("content differs".to_string()))
                    }
                }
                _ => (
                    EntryStatus::Error,
                    Some("could not read one side".to_string()),
                ),
            }
        }
        (Some(_), None) => (EntryStatus::LeftOnly, None),
        (None, Some(_)) => (EntryStatus::RightOnly, None),
        (None, None) => (EntryStatus::Same, None),
    }
}

fn kind_label(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::File => "file",
        EntryKind::Dir => "directory",
        EntryKind::Symlink => "symlink",
        EntryKind::Other => "special file",
    }
}

/// Cheap check whether two files have identical content.
pub fn files_equal(left: &Path, right: &Path) -> io::Result<bool> {
    let left_meta = fs::metadata(left)?;
    let right_meta = fs::metadata(right)?;
    if left_meta.len() != right_meta.len() {
        return Ok(false);
    }
    if !left_meta.is_file() || !right_meta.is_file() {
        return Ok(false);
    }
    let left_text = read_text(left);
    let right_text = read_text(right);
    if let (Ok(a), Ok(b)) = (&left_text, &right_text)
        && !a.binary
        && !b.binary
    {
        return Ok(a.text == b.text);
    }
    Ok(file_hash(left) == file_hash(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cleave-test-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
    }

    #[test]
    fn finds_same_modified_and_missing_files() {
        let left = temp_dir("left");
        let right = temp_dir("right");
        write(&left.join("same.txt"), "same");
        write(&right.join("same.txt"), "same");
        write(&left.join("changed.txt"), "one");
        write(&right.join("changed.txt"), "two");
        write(&left.join("only-left.txt"), "left");
        write(&right.join("only-right.txt"), "right");
        write(&left.join("nested/deep.txt"), "deep");
        write(&right.join("nested/deep.txt"), "deep");

        let comparison = compare_dirs(&left, &right, &CompareOptions::new()).unwrap();
        assert_eq!(comparison.stats.total, 5);
        assert_eq!(comparison.stats.same, 2);
        assert_eq!(comparison.stats.modified, 1);
        assert_eq!(comparison.stats.left_only, 1);
        assert_eq!(comparison.stats.right_only, 1);
        assert_eq!(comparison.stats.differences(), 3);

        let filtered = comparison.filtered("changed", false);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].status, EntryStatus::Modified);

        fs::remove_dir_all(&left).ok();
        fs::remove_dir_all(&right).ok();
    }

    #[test]
    fn ignores_git_and_target() {
        let left = temp_dir("ignore-left");
        let right = temp_dir("ignore-right");
        write(&left.join(".git/config"), "x");
        write(&left.join("target/debug/app"), "x");
        write(&left.join("src/main.rs"), "fn main() {}");
        write(&right.join("src/main.rs"), "fn main() {}");
        let comparison = compare_dirs(&left, &right, &CompareOptions::new()).unwrap();
        assert_eq!(comparison.stats.total, 1);
        assert_eq!(comparison.stats.same, 1);
        fs::remove_dir_all(&left).ok();
        fs::remove_dir_all(&right).ok();
    }

    #[test]
    fn wildcard_patterns() {
        assert!(wildcard_match("*.tmp", "cache.tmp"));
        assert!(wildcard_match("*.tmp", "CACHE.TMP"));
        assert!(wildcard_match(".git", ".git"));
        assert!(!wildcard_match(".git", "src/.git"));
        assert!(wildcard_match("file?.rs", "file1.rs"));
        assert!(!wildcard_match("file?.rs", "file10.rs"));
        assert!(wildcard_match("*", "anything"));
        assert!(!wildcard_match("code*", "encode"));
    }

    #[test]
    fn extra_patterns_skip_matching_names() {
        let left = temp_dir("patterns-left");
        let right = temp_dir("patterns-right");
        write(&left.join("keep.rs"), "same");
        write(&right.join("keep.rs"), "same");
        write(&left.join("scratch.tmp"), "a");
        write(&right.join("scratch.tmp"), "b");
        let mut options = CompareOptions::new();
        options.ignore.push("*.tmp".to_string());
        let comparison = compare_dirs(&left, &right, &options).unwrap();
        assert_eq!(comparison.stats.total, 1);
        assert_eq!(comparison.stats.same, 1);
        fs::remove_dir_all(&left).ok();
        fs::remove_dir_all(&right).ok();
    }
}
