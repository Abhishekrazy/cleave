// SPDX-License-Identifier: GPL-3.0-or-later

//! File loading, encoding detection and small text helpers.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

/// Files larger than this are not loaded into the diff view.
pub const MAX_TEXT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Latin1,
    Lossy,
}

impl Encoding {
    pub const ALL: [Encoding; 5] = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Latin1,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Latin1 => "Latin-1",
            Encoding::Lossy => "UTF-8 (lossy)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    Crlf,
    Cr,
    Mixed,
    None,
}

impl LineEnding {
    pub fn label(&self) -> &'static str {
        match self {
            LineEnding::Lf => "LF",
            LineEnding::Crlf => "CRLF",
            LineEnding::Cr => "CR",
            LineEnding::Mixed => "mixed endings",
            LineEnding::None => "no line endings",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TextFile {
    pub text: String,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub byte_len: u64,
    pub binary: bool,
    pub truncated: bool,
}

impl TextFile {
    pub fn line_count(&self) -> usize {
        if self.text.is_empty() {
            0
        } else {
            self.text.lines().count()
        }
    }
}

/// Read a file as text, rejecting binary content.
pub fn read_text(path: &Path) -> io::Result<TextFile> {
    let meta = fs::metadata(path)?;
    if meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path is a directory",
        ));
    }
    let mut file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    // Read one byte past the limit so truncation is detectable.
    file.by_ref()
        .take(MAX_TEXT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() as u64 > MAX_TEXT_BYTES;
    if truncated {
        bytes.truncate(MAX_TEXT_BYTES as usize);
        // Avoid splitting a UTF-8 sequence at the cut point.
        while !bytes.is_empty() && std::str::from_utf8(&bytes).is_err() {
            bytes.pop();
        }
    }
    let (text, encoding, binary) = decode(&bytes);
    let line_ending = detect_line_ending(&text);
    Ok(TextFile {
        text,
        encoding,
        line_ending,
        byte_len: meta.len(),
        binary,
        truncated,
    })
}

/// Decode bytes to text, detecting a BOM or falling back to lossy UTF-8.
pub fn decode(bytes: &[u8]) -> (String, Encoding, bool) {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let body = &bytes[3..];
        if looks_binary(body) {
            return (String::new(), Encoding::Utf8Bom, true);
        }
        return (
            String::from_utf8_lossy(body).into_owned(),
            Encoding::Utf8Bom,
            false,
        );
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let body = &bytes[2..];
        let text = decode_utf16(body, true);
        return (text, Encoding::Utf16Le, false);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let body = &bytes[2..];
        let text = decode_utf16(body, false);
        return (text, Encoding::Utf16Be, false);
    }
    if looks_binary(bytes) {
        return (String::new(), Encoding::Utf8, true);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_string(), Encoding::Utf8, false),
        Err(_) => (
            String::from_utf8_lossy(bytes).into_owned(),
            Encoding::Lossy,
            false,
        ),
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// Heuristic binary check, matching what editors usually consider binary.
pub fn looks_binary(bytes: &[u8]) -> bool {
    let sample_len = bytes.len().min(8000);
    let sample = &bytes[..sample_len];
    if sample.contains(&0) {
        return true;
    }
    if sample.is_empty() {
        return false;
    }
    let control = sample
        .iter()
        .filter(|b| {
            let b = **b;
            b < 0x09 || (b > 0x0D && b < 0x20 && b != 0x1B)
        })
        .count();
    control * 100 / sample.len() > 10
}

pub fn detect_line_ending(text: &str) -> LineEnding {
    let bytes = text.as_bytes();
    let mut crlf = 0usize;
    let mut lf = 0usize;
    let mut cr = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                if bytes.get(i + 1) == Some(&b'\n') {
                    crlf += 1;
                    i += 1;
                } else {
                    cr += 1;
                }
            }
            b'\n' => lf += 1,
            _ => {}
        }
        i += 1;
    }
    let kinds = [crlf, lf, cr].iter().filter(|n| **n > 0).count();
    if kinds == 0 {
        LineEnding::None
    } else if kinds > 1 {
        LineEnding::Mixed
    } else if crlf > 0 {
        LineEnding::Crlf
    } else if cr > 0 {
        LineEnding::Cr
    } else {
        LineEnding::Lf
    }
}

/// Read a file as text with an explicitly selected encoding.
pub fn read_text_as(path: &Path, encoding: Encoding) -> io::Result<TextFile> {
    let meta = fs::metadata(path)?;
    if meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path is a directory",
        ));
    }
    let mut file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_TEXT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() as u64 > MAX_TEXT_BYTES;
    if truncated {
        bytes.truncate(MAX_TEXT_BYTES as usize);
    }
    let (text, binary) = decode_as(&bytes, encoding);
    let line_ending = detect_line_ending(&text);
    Ok(TextFile {
        text,
        encoding,
        line_ending,
        byte_len: meta.len(),
        binary,
        truncated,
    })
}

/// Decode bytes using a forced encoding, skipping a matching BOM when present.
pub fn decode_as(bytes: &[u8], encoding: Encoding) -> (String, bool) {
    match encoding {
        Encoding::Utf8 | Encoding::Lossy => {
            let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            if looks_binary(body) {
                return (String::new(), true);
            }
            match std::str::from_utf8(body) {
                Ok(text) => (text.to_string(), false),
                Err(_) => (String::from_utf8_lossy(body).into_owned(), false),
            }
        }
        Encoding::Utf8Bom => {
            let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            if looks_binary(body) {
                return (String::new(), true);
            }
            (String::from_utf8_lossy(body).into_owned(), false)
        }
        Encoding::Utf16Le => {
            let body = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
            (decode_utf16(body, true), false)
        }
        Encoding::Utf16Be => {
            let body = bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes);
            (decode_utf16(body, false), false)
        }
        Encoding::Latin1 => {
            if bytes.contains(&0) {
                return (String::new(), true);
            }
            (bytes.iter().map(|byte| *byte as char).collect(), false)
        }
    }
}

/// Encode text in the same family it was read in, including a BOM when needed.
pub fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Utf8 | Encoding::Lossy => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => {
            let mut bytes = vec![0xEF, 0xBB, 0xBF];
            bytes.extend_from_slice(text.as_bytes());
            bytes
        }
        Encoding::Utf16Le => {
            let mut bytes = vec![0xFF, 0xFE];
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
        Encoding::Utf16Be => {
            let mut bytes = vec![0xFE, 0xFF];
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_be_bytes());
            }
            bytes
        }
        Encoding::Latin1 => text
            .chars()
            .map(|ch| if (ch as u32) <= 0xFF { ch as u8 } else { b'?' })
            .collect(),
    }
}

/// Write text as UTF-8 with the given trailing newline style.
pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    fs::write(path, text.as_bytes())
}

/// Compact human readable byte size.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// Non-cryptographic FNV-1a hash used for fast content comparison.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Stable hash of a file's contents, or `None` when it cannot be read.
pub fn file_hash(path: &Path) -> Option<u64> {
    let mut file = fs::File::open(path).ok()?;
    let mut buffer = [0u8; 64 * 1024];
    let mut hash = 0xcbf29ce484222325u64;
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        for byte in &buffer[..read] {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    Some(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_crlf() {
        assert_eq!(detect_line_ending("a\r\nb\r\n"), LineEnding::Crlf);
        assert_eq!(detect_line_ending("a\nb\n"), LineEnding::Lf);
        assert_eq!(detect_line_ending("a\r\nb\n"), LineEnding::Mixed);
        assert_eq!(detect_line_ending("single"), LineEnding::None);
    }

    #[test]
    fn decodes_bom_and_utf16() {
        let (text, encoding, binary) = decode(&[0xEF, 0xBB, 0xBF, b'h', b'i']);
        assert_eq!(text, "hi");
        assert_eq!(encoding, Encoding::Utf8Bom);
        assert!(!binary);

        let mut le = vec![0xFF, 0xFE];
        for unit in "hi".encode_utf16() {
            le.extend_from_slice(&unit.to_le_bytes());
        }
        let (text, encoding, _) = decode(&le);
        assert_eq!(text, "hi");
        assert_eq!(encoding, Encoding::Utf16Le);
    }

    #[test]
    fn detects_binary() {
        assert!(looks_binary(b"abc\0def"));
        assert!(!looks_binary(b"plain text\nwith lines"));
        let (_, _, binary) = decode(b"%PDF-1.7\0\0");
        assert!(binary);
    }

    #[test]
    fn hashes_are_stable_and_sensitive() {
        assert_eq!(fnv1a(b"hello"), fnv1a(b"hello"));
        assert_ne!(fnv1a(b"hello"), fnv1a(b"hellp"));
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
    }

    #[test]
    fn encodes_back_to_the_original_family() {
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
        ] {
            let bytes = encode("héllo\nwörld", encoding);
            let (text, decoded, binary) = decode(&bytes);
            assert_eq!(text, "héllo\nwörld");
            assert_eq!(decoded, encoding);
            assert!(!binary);
        }

        let bytes = encode("café\nnaïve", Encoding::Latin1);
        let (text, binary) = decode_as(&bytes, Encoding::Latin1);
        assert_eq!(text, "café\nnaïve");
        assert!(!binary);
    }
}
