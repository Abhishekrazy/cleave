// SPDX-License-Identifier: GPL-3.0-or-later

//! Parsing of unified diff patches, as returned by GitHub's pull request files
//! endpoint and by `git diff`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchLineKind {
    /// `diff --git`, `index`, `---`, `+++`, `\ No newline ...`
    Header,
    /// `@@ -a,b +c,d @@`
    Hunk,
    Context,
    Addition,
    Deletion,
}

#[derive(Clone, Debug)]
pub struct PatchLine {
    pub kind: PatchLineKind,
    pub text: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
}

/// Parse a unified patch into display lines with line numbers.
pub fn parse_patch(patch: &str) -> Vec<PatchLine> {
    let mut lines = Vec::new();
    let mut old_line = 0usize;
    let mut new_line = 0usize;
    let mut in_hunk = false;
    let body = patch.strip_suffix('\n').unwrap_or(patch);
    for raw in body.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if raw.starts_with("@@") {
            if let Some((old_start, new_start)) = parse_hunk_header(raw) {
                old_line = old_start;
                new_line = new_start;
            }
            in_hunk = true;
            lines.push(PatchLine {
                kind: PatchLineKind::Hunk,
                text: raw.to_string(),
                old_line: None,
                new_line: None,
            });
            continue;
        }
        if !in_hunk {
            lines.push(PatchLine {
                kind: PatchLineKind::Header,
                text: raw.to_string(),
                old_line: None,
                new_line: None,
            });
            continue;
        }
        if raw.starts_with('\\') {
            lines.push(PatchLine {
                kind: PatchLineKind::Header,
                text: raw.to_string(),
                old_line: None,
                new_line: None,
            });
            continue;
        }
        let kind = match raw.as_bytes().first() {
            Some(b'+') => PatchLineKind::Addition,
            Some(b'-') => PatchLineKind::Deletion,
            Some(b' ') | None => PatchLineKind::Context,
            _ => PatchLineKind::Header,
        };
        let (old_no, new_no) = match kind {
            PatchLineKind::Addition => {
                new_line += 1;
                (None, Some(new_line - 1))
            }
            PatchLineKind::Deletion => {
                old_line += 1;
                (Some(old_line - 1), None)
            }
            PatchLineKind::Context => {
                old_line += 1;
                new_line += 1;
                (Some(old_line - 1), Some(new_line - 1))
            }
            PatchLineKind::Header | PatchLineKind::Hunk => (None, None),
        };
        let text = if raw.is_empty() {
            String::new()
        } else {
            raw[1..].to_string()
        };
        lines.push(PatchLine {
            kind,
            text,
            old_line: old_no,
            new_line: new_no,
        });
    }
    lines
}

fn parse_hunk_header(header: &str) -> Option<(usize, usize)> {
    // @@ -1,4 +1,6 @@ optional context
    let mut parts = header.split_whitespace();
    parts.next()?; // @@
    let old = parts.next()?;
    let new = parts.next()?;
    let old_start = old.strip_prefix('-')?.split(',').next()?.parse().ok()?;
    let new_start = new.strip_prefix('+')?.split(',').next()?.parse().ok()?;
    Some((old_start, new_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str =
        "@@ -1,3 +1,4 @@\n fn main() {\n-    old();\n+    new();\n+    more();\n }\n";

    #[test]
    fn parses_hunk_and_line_numbers() {
        let lines = parse_patch(PATCH);
        assert_eq!(lines[0].kind, PatchLineKind::Hunk);
        assert_eq!(lines[1].kind, PatchLineKind::Context);
        assert_eq!(lines[1].old_line, Some(1));
        assert_eq!(lines[1].new_line, Some(1));
        assert_eq!(lines[2].kind, PatchLineKind::Deletion);
        assert_eq!(lines[2].text, "    old();");
        assert_eq!(lines[2].old_line, Some(2));
        assert_eq!(lines[3].kind, PatchLineKind::Addition);
        assert_eq!(lines[3].new_line, Some(2));
        assert_eq!(lines[4].new_line, Some(3));
        assert_eq!(lines[5].kind, PatchLineKind::Context);
    }

    #[test]
    fn file_headers_are_headers() {
        let lines = parse_patch("diff --git a/x b/x\n--- a/x\n+++ b/x\n");
        assert!(lines.iter().all(|l| l.kind == PatchLineKind::Header));
    }
}
