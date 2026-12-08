// SPDX-License-Identifier: GPL-3.0-or-later

//! A small, dependency-free syntax highlighter.
//!
//! It is not a parser: it recognizes comments, strings, numbers, keywords and
//! a few naming conventions well enough for a diff view, and it keeps block
//! comment state across lines.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Go,
    C,
    Cpp,
    Java,
    CSharp,
    Json,
    Toml,
    Yaml,
    Shell,
    Markdown,
    Html,
    Css,
    Sql,
    Unknown,
}

impl Language {
    pub const ALL: [Language; 18] = [
        Language::Rust,
        Language::Python,
        Language::JavaScript,
        Language::TypeScript,
        Language::Go,
        Language::C,
        Language::Cpp,
        Language::Java,
        Language::CSharp,
        Language::Json,
        Language::Toml,
        Language::Yaml,
        Language::Shell,
        Language::Markdown,
        Language::Html,
        Language::Css,
        Language::Sql,
        Language::Unknown,
    ];

    pub fn from_path(path: &Path) -> Self {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "rs" => Language::Rust,
            "py" | "pyw" => Language::Python,
            "js" | "mjs" | "cjs" | "jsx" => Language::JavaScript,
            "ts" | "tsx" | "mts" | "cts" => Language::TypeScript,
            "go" => Language::Go,
            "c" | "h" => Language::C,
            "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => Language::Cpp,
            "java" | "kt" | "kts" => Language::Java,
            "cs" => Language::CSharp,
            "json" | "jsonc" => Language::Json,
            "toml" => Language::Toml,
            "yaml" | "yml" => Language::Yaml,
            "sh" | "bash" | "zsh" | "ps1" | "psm1" => Language::Shell,
            "md" | "markdown" | "mdx" => Language::Markdown,
            "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => Language::Html,
            "css" | "scss" | "sass" | "less" => Language::Css,
            "sql" => Language::Sql,
            _ => Language::Unknown,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::Python => "Python",
            Language::JavaScript => "JavaScript",
            Language::TypeScript => "TypeScript",
            Language::Go => "Go",
            Language::C => "C",
            Language::Cpp => "C++",
            Language::Java => "Java",
            Language::CSharp => "C#",
            Language::Json => "JSON",
            Language::Toml => "TOML",
            Language::Yaml => "YAML",
            Language::Shell => "Shell",
            Language::Markdown => "Markdown",
            Language::Html => "HTML",
            Language::Css => "CSS",
            Language::Sql => "SQL",
            Language::Unknown => "Plain Text",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.label() == label)
    }

    fn keywords(&self) -> &'static [&'static str] {
        match self {
            Language::Rust => &[
                "as",
                "async",
                "await",
                "break",
                "const",
                "continue",
                "crate",
                "dyn",
                "else",
                "enum",
                "extern",
                "false",
                "fn",
                "for",
                "if",
                "impl",
                "in",
                "let",
                "loop",
                "match",
                "mod",
                "move",
                "mut",
                "pub",
                "ref",
                "return",
                "self",
                "Self",
                "static",
                "struct",
                "super",
                "trait",
                "true",
                "type",
                "unsafe",
                "use",
                "where",
                "while",
                "yield",
                "macro_rules",
            ],
            Language::Python => &[
                "and", "as", "assert", "async", "await", "break", "class", "continue", "def",
                "del", "elif", "else", "except", "False", "finally", "for", "from", "global", "if",
                "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise",
                "return", "True", "try", "while", "with", "yield", "match", "case",
            ],
            Language::JavaScript | Language::TypeScript => &[
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "debugger",
                "default",
                "delete",
                "do",
                "else",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "import",
                "in",
                "instanceof",
                "interface",
                "let",
                "new",
                "null",
                "of",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "type",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "yield",
                "enum",
                "implements",
                "private",
                "protected",
                "public",
                "readonly",
                "declare",
                "namespace",
                "as",
                "satisfies",
            ],
            Language::Go => &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "type",
                "var",
                "nil",
                "true",
                "false",
            ],
            Language::C | Language::Cpp => &[
                "auto",
                "break",
                "case",
                "class",
                "const",
                "constexpr",
                "continue",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "explicit",
                "extern",
                "false",
                "for",
                "friend",
                "goto",
                "if",
                "inline",
                "namespace",
                "new",
                "nullptr",
                "operator",
                "private",
                "protected",
                "public",
                "register",
                "return",
                "sizeof",
                "static",
                "struct",
                "switch",
                "template",
                "this",
                "throw",
                "true",
                "try",
                "typedef",
                "typename",
                "union",
                "using",
                "virtual",
                "void",
                "volatile",
                "while",
            ],
            Language::Java => &[
                "abstract",
                "assert",
                "boolean",
                "break",
                "byte",
                "case",
                "catch",
                "char",
                "class",
                "const",
                "continue",
                "default",
                "do",
                "double",
                "else",
                "enum",
                "extends",
                "final",
                "finally",
                "float",
                "for",
                "if",
                "implements",
                "import",
                "instanceof",
                "int",
                "interface",
                "long",
                "native",
                "new",
                "null",
                "package",
                "private",
                "protected",
                "public",
                "return",
                "short",
                "static",
                "super",
                "switch",
                "synchronized",
                "this",
                "throw",
                "throws",
                "transient",
                "true",
                "false",
                "try",
                "void",
                "volatile",
                "while",
            ],
            Language::CSharp => &[
                "abstract",
                "as",
                "async",
                "await",
                "base",
                "bool",
                "break",
                "byte",
                "case",
                "catch",
                "char",
                "class",
                "const",
                "continue",
                "decimal",
                "default",
                "delegate",
                "do",
                "double",
                "else",
                "enum",
                "event",
                "explicit",
                "extern",
                "false",
                "finally",
                "fixed",
                "float",
                "for",
                "foreach",
                "get",
                "if",
                "implicit",
                "in",
                "int",
                "interface",
                "internal",
                "is",
                "lock",
                "long",
                "namespace",
                "new",
                "null",
                "object",
                "operator",
                "out",
                "override",
                "params",
                "private",
                "protected",
                "public",
                "readonly",
                "record",
                "ref",
                "return",
                "sealed",
                "set",
                "short",
                "sizeof",
                "stackalloc",
                "static",
                "string",
                "struct",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "typeof",
                "uint",
                "ulong",
                "using",
                "var",
                "virtual",
                "void",
                "while",
            ],
            Language::Shell => &[
                "case", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if", "in",
                "local", "return", "select", "then", "until", "while", "export", "echo", "set",
            ],
            Language::Sql => &[
                "SELECT",
                "FROM",
                "WHERE",
                "JOIN",
                "LEFT",
                "RIGHT",
                "INNER",
                "OUTER",
                "ON",
                "GROUP",
                "BY",
                "ORDER",
                "HAVING",
                "LIMIT",
                "OFFSET",
                "INSERT",
                "INTO",
                "VALUES",
                "UPDATE",
                "SET",
                "DELETE",
                "CREATE",
                "TABLE",
                "INDEX",
                "VIEW",
                "ALTER",
                "DROP",
                "AS",
                "AND",
                "OR",
                "NOT",
                "NULL",
                "PRIMARY",
                "KEY",
                "FOREIGN",
                "REFERENCES",
                "DISTINCT",
                "UNION",
                "ALL",
                "CASE",
                "WHEN",
                "THEN",
                "ELSE",
                "END",
                "WITH",
            ],
            _ => &[],
        }
    }

    fn line_comment(&self) -> Option<&'static str> {
        match self {
            Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Go
            | Language::C
            | Language::Cpp
            | Language::Java
            | Language::CSharp => Some("//"),
            Language::Python | Language::Toml | Language::Yaml | Language::Shell => Some("#"),
            Language::Sql => Some("--"),
            _ => None,
        }
    }

    fn block_comment(&self) -> Option<(&'static str, &'static str)> {
        match self {
            Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Go
            | Language::C
            | Language::Cpp
            | Language::Java
            | Language::CSharp
            | Language::Css
            | Language::Sql => Some(("/*", "*/")),
            Language::Html => Some(("<!--", "-->")),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Keyword,
    Type,
    String,
    Comment,
    Number,
    Function,
    Property,
    Operator,
    Tag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSpan {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

#[derive(Clone, Debug)]
pub struct Highlighter {
    language: Language,
    in_block_comment: bool,
    in_triple_string: Option<&'static str>,
}

impl Highlighter {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            in_block_comment: false,
            in_triple_string: None,
        }
    }

    pub fn for_path(path: &Path) -> Self {
        Self::new(Language::from_path(path))
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn highlight(&mut self, line: &str) -> Vec<TokenSpan> {
        let mut spans = Vec::new();
        if self.language == Language::Markdown {
            self.highlight_markdown(line, &mut spans);
            return spans;
        }
        if self.language == Language::Html {
            self.highlight_html(line, &mut spans);
            return spans;
        }
        if self.language == Language::Json {
            self.highlight_json(line, &mut spans);
            return spans;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        if let Some(delimiter) = self.in_triple_string {
            match line.find(delimiter) {
                Some(end) => {
                    spans.push(TokenSpan {
                        start: 0,
                        end: end + delimiter.len(),
                        kind: TokenKind::String,
                    });
                    self.in_triple_string = None;
                    i = end + delimiter.len();
                }
                None => {
                    if !line.is_empty() {
                        spans.push(TokenSpan {
                            start: 0,
                            end: line.len(),
                            kind: TokenKind::String,
                        });
                    }
                    return spans;
                }
            }
        }
        if self.in_block_comment {
            let (_, close) = self.language.block_comment().unwrap_or(("/*", "*/"));
            match line[i..].find(close) {
                Some(offset) => {
                    let end = i + offset + close.len();
                    spans.push(TokenSpan {
                        start: i,
                        end,
                        kind: TokenKind::Comment,
                    });
                    self.in_block_comment = false;
                    i = end;
                }
                None => {
                    if i < line.len() {
                        spans.push(TokenSpan {
                            start: i,
                            end: line.len(),
                            kind: TokenKind::Comment,
                        });
                    }
                    return spans;
                }
            }
        }
        while i < bytes.len() {
            let rest = &line[i..];
            let ch = rest.chars().next().unwrap();
            let len = ch.len_utf8();

            if let Some((open, close)) = self.language.block_comment()
                && rest.starts_with(open)
            {
                match rest[open.len()..].find(close) {
                    Some(offset) => {
                        let end = i + open.len() + offset + close.len();
                        spans.push(TokenSpan {
                            start: i,
                            end,
                            kind: TokenKind::Comment,
                        });
                        i = end;
                    }
                    None => {
                        spans.push(TokenSpan {
                            start: i,
                            end: line.len(),
                            kind: TokenKind::Comment,
                        });
                        self.in_block_comment = true;
                        break;
                    }
                }
                continue;
            }

            if let Some(prefix) = self.language.line_comment()
                && rest.starts_with(prefix)
            {
                spans.push(TokenSpan {
                    start: i,
                    end: line.len(),
                    kind: TokenKind::Comment,
                });
                break;
            }

            if let Language::Python = self.language {
                let mut matched_triple = false;
                for quote in ["\"\"\"", "'''"] {
                    if rest.starts_with(quote) {
                        matched_triple = true;
                        match rest.strip_prefix(quote).unwrap_or("").find(quote) {
                            Some(offset) => {
                                let end = i + quote.len() + offset + quote.len();
                                spans.push(TokenSpan {
                                    start: i,
                                    end,
                                    kind: TokenKind::String,
                                });
                                i = end;
                            }
                            None => {
                                spans.push(TokenSpan {
                                    start: i,
                                    end: line.len(),
                                    kind: TokenKind::String,
                                });
                                self.in_triple_string =
                                    Some(if quote == "\"\"\"" { "\"\"\"" } else { "'''" });
                                return spans;
                            }
                        }
                        break;
                    }
                }
                if matched_triple {
                    continue;
                }
            }

            if ch == '"'
                || ch == '\''
                || (ch == '`'
                    && matches!(self.language, Language::JavaScript | Language::TypeScript))
            {
                // In Rust a leading apostrophe is usually a lifetime such as
                // `'a`, not a character literal. Only treat it as a string
                // when a closing quote sits close by.
                if ch == '\'' && self.language == Language::Rust && !looks_like_char_literal(rest) {
                    i += len;
                    continue;
                }
                let end = find_string_end(rest, ch);
                spans.push(TokenSpan {
                    start: i,
                    end: i + end,
                    kind: TokenKind::String,
                });
                i += end;
                continue;
            }

            if ch.is_ascii_digit() {
                let mut end = i + len;
                while end < line.len() {
                    let c = line[end..].chars().next().unwrap();
                    if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | 'x' | 'X') {
                        end += c.len_utf8();
                    } else {
                        break;
                    }
                }
                spans.push(TokenSpan {
                    start: i,
                    end,
                    kind: TokenKind::Number,
                });
                i = end;
                continue;
            }

            if ch.is_alphanumeric() || ch == '_' || ch == '$' {
                let mut end = i + len;
                while end < line.len() {
                    let c = line[end..].chars().next().unwrap();
                    if c.is_alphanumeric() || c == '_' || c == '$' {
                        end += c.len_utf8();
                    } else {
                        break;
                    }
                }
                let word = &line[i..end];
                let after = line[end..].trim_start();
                let next_char = after.chars().next();
                let previous = line[..i].chars().next_back();
                let kind = if self.language.keywords().contains(&word) {
                    Some(TokenKind::Keyword)
                } else if next_char == Some('(')
                    && (previous == Some('.')
                        || word.chars().next().is_some_and(|c| c.is_alphabetic()))
                {
                    Some(TokenKind::Function)
                } else if word.chars().next().is_some_and(|c| c.is_uppercase()) {
                    Some(TokenKind::Type)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    spans.push(TokenSpan {
                        start: i,
                        end,
                        kind,
                    });
                }
                i = end;
                continue;
            }

            if matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | ';' | ',' | ':') {
                // Punctuation is left in the default color on purpose.
                i += len;
                continue;
            }
            if ch.is_whitespace() {
                i += len;
                continue;
            }
            i += len;
        }
        spans
    }

    fn highlight_markdown(&mut self, line: &str, spans: &mut Vec<TokenSpan>) {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            spans.push(TokenSpan {
                start: 0,
                end: line.len(),
                kind: TokenKind::Keyword,
            });
            return;
        }
        if trimmed.starts_with('`') || trimmed.starts_with("```") {
            spans.push(TokenSpan {
                start: 0,
                end: line.len(),
                kind: TokenKind::String,
            });
            return;
        }
        if trimmed.starts_with('>') {
            spans.push(TokenSpan {
                start: 0,
                end: line.len(),
                kind: TokenKind::Comment,
            });
        }
    }

    fn highlight_html(&mut self, line: &str, spans: &mut Vec<TokenSpan>) {
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let rest = &line[i..];
            if let Some(offset) = rest.find("<!--") {
                let start = i + offset;
                if let Some(close) = line[start + 4..].find("-->") {
                    let end = start + 4 + close + 3;
                    spans.push(TokenSpan {
                        start,
                        end,
                        kind: TokenKind::Comment,
                    });
                    i = end;
                    continue;
                }
                spans.push(TokenSpan {
                    start,
                    end: line.len(),
                    kind: TokenKind::Comment,
                });
                return;
            }
            if let Some(offset) = rest.find('<') {
                let start = i + offset;
                let end = line[start..]
                    .find('>')
                    .map(|close| start + close + 1)
                    .unwrap_or(line.len());
                spans.push(TokenSpan {
                    start,
                    end,
                    kind: TokenKind::Tag,
                });
                i = end;
                continue;
            }
            if let Some(offset) = rest.find('"') {
                let start = i + offset;
                let end = find_string_end(&line[start..], '"') + start;
                spans.push(TokenSpan {
                    start,
                    end,
                    kind: TokenKind::String,
                });
                i = end;
                continue;
            }
            break;
        }
    }

    fn highlight_json(&mut self, line: &str, spans: &mut Vec<TokenSpan>) {
        let mut i = 0;
        let bytes = line.as_bytes();
        while i < bytes.len() {
            let ch = line[i..].chars().next().unwrap();
            if ch == '"' {
                let end = find_string_end(&line[i..], '"') + i;
                let after = line[end..].trim_start();
                let kind = if after.starts_with(':') {
                    TokenKind::Property
                } else {
                    TokenKind::String
                };
                spans.push(TokenSpan {
                    start: i,
                    end,
                    kind,
                });
                i = end;
                continue;
            }
            if ch.is_ascii_digit() || (ch == '-' && line[i..].len() > 1) {
                let mut end = i + ch.len_utf8();
                while end < line.len() {
                    let c = line[end..].chars().next().unwrap();
                    if c.is_ascii_digit()
                        || c == '.'
                        || c == 'e'
                        || c == 'E'
                        || c == '+'
                        || c == '-'
                    {
                        end += c.len_utf8();
                    } else {
                        break;
                    }
                }
                spans.push(TokenSpan {
                    start: i,
                    end,
                    kind: TokenKind::Number,
                });
                i = end;
                continue;
            }
            if let Some(offset) = line[i..]
                .find("true")
                .or_else(|| line[i..].find("false"))
                .or_else(|| line[i..].find("null"))
            {
                let start = i + offset;
                if start > i {
                    i = start;
                    continue;
                }
                let word_len = if line[i..].starts_with("false") { 5 } else { 4 };
                spans.push(TokenSpan {
                    start: i,
                    end: i + word_len,
                    kind: TokenKind::Keyword,
                });
                i += word_len;
                continue;
            }
            i += ch.len_utf8();
        }
    }
}

fn looks_like_char_literal(text: &str) -> bool {
    let body = &text[1..];
    body.find('\'').is_some_and(|offset| offset <= 10)
}

fn find_string_end(text: &str, quote: char) -> usize {
    let mut escaped = false;
    let mut index = 0;
    for (i, ch) in text.char_indices() {
        if i == 0 {
            index = ch.len_utf8();
            continue;
        }
        if escaped {
            escaped = false;
            index = i + ch.len_utf8();
            continue;
        }
        if ch == '\\' {
            escaped = true;
            index = i + ch.len_utf8();
            continue;
        }
        if ch == quote {
            return i + ch.len_utf8();
        }
        index = i + ch.len_utf8();
    }
    text.len().max(index)
}

/// Highlight a whole file once; the returned spans line up with `lines`.
pub fn highlight_lines(path: &Path, lines: &[String]) -> Vec<Vec<TokenSpan>> {
    highlight_lines_for(Language::from_path(path), lines)
}

/// Highlight using an explicitly selected language.
pub fn highlight_lines_for(language: Language, lines: &[String]) -> Vec<Vec<TokenSpan>> {
    if language == Language::Unknown {
        return Vec::new();
    }
    let mut highlighter = Highlighter::new(language);
    lines
        .iter()
        .map(|line| highlighter.highlight(line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_keyword_and_string() {
        let mut highlighter = Highlighter::new(Language::Rust);
        let spans = highlighter.highlight(r#"let name = "cleave";"#);
        assert!(spans.iter().any(|s| s.kind == TokenKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == TokenKind::String));
    }

    #[test]
    fn block_comment_state_survives_lines() {
        let mut highlighter = Highlighter::new(Language::C);
        let first = highlighter.highlight("/* start");
        assert_eq!(first[0].kind, TokenKind::Comment);
        let second = highlighter.highlight("still inside */ int x;");
        assert_eq!(second[0].kind, TokenKind::Comment);
        let third = highlighter.highlight("int y;");
        assert!(third.iter().all(|s| s.kind != TokenKind::Comment));
    }

    #[test]
    fn python_triple_quote_spans_lines() {
        let mut highlighter = Highlighter::new(Language::Python);
        let first = highlighter.highlight("text = \"\"\"hello");
        assert!(first.iter().any(|s| s.kind == TokenKind::String));
        let second = highlighter.highlight("world\"\"\"");
        assert_eq!(second[0].kind, TokenKind::String);
    }

    #[test]
    fn json_keys_are_properties() {
        let mut highlighter = Highlighter::new(Language::Json);
        let spans = highlighter.highlight(r#"  "name": "cleave","#);
        assert!(spans.iter().any(|s| s.kind == TokenKind::Property));
        assert!(spans.iter().any(|s| s.kind == TokenKind::String));
    }

    #[test]
    fn language_detection_by_extension() {
        assert_eq!(
            Language::from_path(Path::new("src/main.rs")),
            Language::Rust
        );
        assert_eq!(
            Language::from_path(Path::new("app.tsx")),
            Language::TypeScript
        );
        assert_eq!(
            Language::from_path(Path::new("README.md")),
            Language::Markdown
        );
        assert_eq!(Language::from_path(Path::new("LICENSE")), Language::Unknown);
    }
}
