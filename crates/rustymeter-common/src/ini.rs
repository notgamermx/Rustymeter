use indexmap::IndexMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Ansi,
    Utf8,
    Utf16Le,
}

#[derive(Debug, Clone)]
pub struct DecodedText {
    pub text: String,
    pub encoding: Encoding,
    pub has_bom: bool,
}

impl DecodedText {
    pub fn from_bytes(data: &[u8]) -> Self {
        if data.is_empty() {
            return Self {
                text: String::new(),
                encoding: Encoding::Utf8,
                has_bom: false,
            };
        }

        // UTF-8 BOM
        if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
            let text = String::from_utf8_lossy(&data[3..]).into_owned();
            return Self {
                text,
                encoding: Encoding::Utf8,
                has_bom: true,
            };
        }

        // UTF-16LE BOM
        if data.starts_with(&[0xFF, 0xFE]) {
            let body = &data[2..];
            let text = decode_utf16le(body);
            return Self {
                text,
                encoding: Encoding::Utf16Le,
                has_bom: true,
            };
        }

        // UTF-16BE BOM — reject as empty (Rainmeter behavior)
        if data.starts_with(&[0xFE, 0xFF]) {
            return Self {
                text: String::new(),
                encoding: Encoding::Utf16Le,
                has_bom: true,
            };
        }

        // BOMless UTF-16LE detection: even length & NUL bytes in odd positions
        if data.len() >= 2 && data.len() % 2 == 0 {
            let has_nul_odd = data.chunks_exact(2).any(|c| c[1] == 0 && c[0] != 0);
            if has_nul_odd {
                return Self {
                    text: decode_utf16le(data),
                    encoding: Encoding::Utf16Le,
                    has_bom: false,
                };
            }
        }

        // Strictly valid UTF-8
        if let Ok(s) = std::str::from_utf8(data) {
            return Self {
                text: s.to_owned(),
                encoding: Encoding::Utf8,
                has_bom: false,
            };
        }

        // Fallback to Windows-1252 / ANSI
        let (decoded, _, _) = encoding_rs::WINDOWS_1252.decode(data);
        Self {
            text: decoded.into_owned(),
            encoding: Encoding::Ansi,
            has_bom: false,
        }
    }

    pub fn from_file(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let bytes = fs::read(path)?;
        Ok(Self::from_bytes(&bytes))
    }

    pub fn encode(&self) -> Vec<u8> {
        encode_text(&self.text, self.encoding, self.has_bom)
    }

    /// Walks every `[Section]` and `key=value` line in file order, reporting duplicates.
    pub fn parse<FS, FK>(&self, mut on_section: FS, mut on_kv: FK)
    where
        FS: FnMut(&str),
        FK: FnMut(&str, &str),
    {
        let mut in_section = false;
        for raw_line in self.text.split(['\r', '\n']) {
            let line = trim_win(raw_line);
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some(sec_name) = parse_section_header(line) {
                in_section = !sec_name.is_empty();
                if in_section {
                    on_section(sec_name);
                }
                continue;
            }
            if in_section {
                if let Some((k, v)) = parse_key_value(line) {
                    on_kv(k, v);
                }
            }
        }
    }
}

pub fn decode_utf16le(bytes: &[u8]) -> String {
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&u16s)
}

pub fn encode_text(text: &str, encoding: Encoding, has_bom: bool) -> Vec<u8> {
    let mut out = Vec::new();
    match encoding {
        Encoding::Utf8 => {
            if has_bom {
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            out.extend_from_slice(text.as_bytes());
        }
        Encoding::Utf16Le => {
            if has_bom {
                out.extend_from_slice(&[0xFF, 0xFE]);
            }
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
        }
        Encoding::Ansi => {
            let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(text);
            out.extend_from_slice(&bytes);
        }
    }
    out
}

/// Trims only characters <= U+0020, matching Win32 private-profile semantics.
pub fn trim_win(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) <= 0x20)
}

pub fn parse_section_header(line: &str) -> Option<&str> {
    let trimmed = trim_win(line);
    let rest = trimmed.strip_prefix('[')?;
    let name = match rest.find(']') {
        Some(end) => &rest[..end],
        None => rest,
    };
    Some(trim_win(name))
}

pub fn parse_key_value(line: &str) -> Option<(&str, &str)> {
    let trimmed = trim_win(line);
    if trimmed.is_empty() || trimmed.starts_with(';') {
        return None;
    }
    let eq = trimmed.find('=')?;
    let key = trim_win(&trimmed[..eq]);
    if key.is_empty() {
        return None;
    }
    let mut val = trim_win(&trimmed[eq + 1..]);
    if val.len() >= 2 {
        let bytes = val.as_bytes();
        if (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
        {
            val = &val[1..val.len() - 1];
        }
    }
    Some((key, val))
}

/// Case-insensitive key lookup section preserving original spelling and order.
#[derive(Debug, Clone, Default)]
pub struct IniSection {
    entries: IndexMap<String, (String, String)>, // lowercase key -> (orig key, value)
}

impl IniSection {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .get(&key.to_ascii_lowercase())
            .map(|(_, v)| v.as_str())
    }

    pub fn get_or(&self, key: &str, default: &str) -> String {
        self.get(key)
            .map(|s| s.to_owned())
            .unwrap_or_else(|| default.to_owned())
    }

    pub fn get_int(&self, key: &str, default: i32) -> i32 {
        self.get(key)
            .and_then(|s| s.trim().parse::<i32>().ok())
            .unwrap_or(default)
    }

    pub fn insert_if_absent(&mut self, key: &str, value: &str) {
        let lk = key.to_ascii_lowercase();
        self.entries
            .entry(lk)
            .or_insert_with(|| (key.to_owned(), value.to_owned()));
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.values().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

pub fn read_section(path: impl AsRef<Path>, section_name: &str) -> IniSection {
    let mut section = IniSection::default();
    let Ok(decoded) = DecodedText::from_file(path) else {
        return section;
    };
    read_section_from_decoded(&decoded, section_name, &mut section);
    section
}

pub fn read_section_from_decoded(decoded: &DecodedText, section_name: &str, out: &mut IniSection) {
    let target = section_name.to_ascii_lowercase();
    let mut matched = false;
    for raw_line in decoded.text.split(['\r', '\n']) {
        let line = trim_win(raw_line);
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(name) = parse_section_header(line) {
            if matched {
                break;
            }
            if name.to_ascii_lowercase() == target {
                matched = true;
            }
            continue;
        }
        if matched {
            if let Some((k, v)) = parse_key_value(line) {
                out.insert_if_absent(k, v);
            }
        }
    }
}

pub fn read_value(path: impl AsRef<Path>, section_name: &str, key: &str, default: &str) -> String {
    read_section(path, section_name).get_or(key, default)
}

pub fn read_section_names(path: impl AsRef<Path>) -> Vec<String> {
    let Ok(decoded) = DecodedText::from_file(path) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    decoded.parse(|sec| names.push(sec.to_owned()), |_, _| {});
    names
}

pub fn read_ordered_section(path: impl AsRef<Path>, section_name: &str) -> Vec<(String, String)> {
    let Ok(decoded) = DecodedText::from_file(path) else {
        return Vec::new();
    };
    let target = section_name.to_ascii_lowercase();
    let mut matched = false;
    let mut out = Vec::new();
    for raw_line in decoded.text.split(['\r', '\n']) {
        let line = trim_win(raw_line);
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(name) = parse_section_header(line) {
            if matched {
                break;
            }
            if name.to_ascii_lowercase() == target {
                matched = true;
            }
            continue;
        }
        if matched {
            if let Some((k, v)) = parse_key_value(line) {
                out.push((k.to_owned(), v.to_owned()));
            }
        }
    }
    out
}

/// Writes or updates a key/value in an INI file while preserving encoding and untouched lines.
pub fn write_key_value(
    path: impl AsRef<Path>,
    section_name: &str,
    key: &str,
    value: &str,
) -> std::io::Result<()> {
    let path = path.as_ref();
    let (mut lines, encoding, has_bom) = if path.exists() {
        let decoded = DecodedText::from_file(path)?;
        let lines: Vec<String> = split_lines_preserving(&decoded.text);
        (lines, decoded.encoding, decoded.has_bom)
    } else {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        (Vec::new(), Encoding::Utf8, false)
    };

    let target_sec = section_name.to_ascii_lowercase();
    let target_key = key.to_ascii_lowercase();
    let mut in_target = false;
    let mut sec_found = false;
    let mut sec_insert_at = lines.len();
    let mut updated = false;

    for (i, line) in lines.iter_mut().enumerate() {
        let trimmed = trim_win(line);
        if let Some(name) = parse_section_header(trimmed) {
            if in_target {
                sec_insert_at = i;
                break;
            }
            if !sec_found && name.to_ascii_lowercase() == target_sec {
                in_target = true;
                sec_found = true;
                sec_insert_at = i + 1;
            }
            continue;
        }
        if in_target {
            if !trimmed.is_empty() && !trimmed.starts_with(';') {
                if let Some(eq) = line.find('=') {
                    let k = trim_win(&line[..eq]);
                    if k.to_ascii_lowercase() == target_key {
                        let prefix = &line[..eq + 1];
                        *line = format!("{prefix}{value}");
                        updated = true;
                        break;
                    }
                }
            }
            sec_insert_at = i + 1;
        }
    }

    if !updated {
        if sec_found {
            // Insert before trailing blank lines inside the section
            while sec_insert_at > 0 && trim_win(&lines[sec_insert_at - 1]).is_empty() {
                sec_insert_at -= 1;
            }
            lines.insert(sec_insert_at, format!("{key}={value}"));
        } else {
            if !lines.is_empty() && !lines.last().map(|s| trim_win(s).is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
            lines.push(format!("[{section_name}]"));
            lines.push(format!("{key}={value}"));
        }
    }

    let mut out_text = lines.join("\r\n");
    if !out_text.is_empty() {
        out_text.push_str("\r\n");
    }
    let encoded = encode_text(&out_text, encoding, has_bom);
    fs::write(path, encoded)
}

pub fn delete_key(path: impl AsRef<Path>, section_name: &str, key: &str) -> std::io::Result<()> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(());
    }
    let decoded = DecodedText::from_file(path)?;
    let lines = split_lines_preserving(&decoded.text);
    let target_sec = section_name.to_ascii_lowercase();
    let target_key = key.to_ascii_lowercase();
    let mut in_target = false;
    let mut removed = false;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let trimmed = trim_win(&line);
        if let Some(name) = parse_section_header(trimmed) {
            if in_target {
                in_target = false;
            } else if name.to_ascii_lowercase() == target_sec {
                in_target = true;
            }
            out.push(line);
            continue;
        }
        if in_target && !removed && !trimmed.is_empty() && !trimmed.starts_with(';') {
            if let Some(eq) = trimmed.find('=') {
                if trim_win(&trimmed[..eq]).to_ascii_lowercase() == target_key {
                    removed = true;
                    continue;
                }
            }
        }
        out.push(line);
    }
    if removed {
        let mut out_text = out.join("\r\n");
        if !out_text.is_empty() {
            out_text.push_str("\r\n");
        }
        fs::write(path, encode_text(&out_text, decoded.encoding, decoded.has_bom))?;
    }
    Ok(())
}

pub fn delete_section(path: impl AsRef<Path>, section_name: &str) -> std::io::Result<()> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(());
    }
    let decoded = DecodedText::from_file(path)?;
    let lines = split_lines_preserving(&decoded.text);
    let target_sec = section_name.to_ascii_lowercase();
    let mut skipping = false;
    let mut removed = false;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let trimmed = trim_win(&line);
        if let Some(name) = parse_section_header(trimmed) {
            if name.to_ascii_lowercase() == target_sec && !removed {
                skipping = true;
                removed = true;
                continue;
            } else if skipping {
                skipping = false;
            }
        }
        if !skipping {
            out.push(line);
        }
    }
    if removed {
        let mut out_text = out.join("\r\n");
        if !out_text.is_empty() {
            out_text.push_str("\r\n");
        }
        fs::write(path, encode_text(&out_text, decoded.encoding, decoded.has_bom))?;
    }
    Ok(())
}

fn split_lines_preserving(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut chars = text.chars().peekable();
    let mut cur = String::new();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            lines.push(std::mem::take(&mut cur));
        } else if c == '\n' {
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_utf8_and_quotes() {
        let data = b"\xEF\xBB\xBF; comment\r\n[Variables]\r\nfoo=\"bar baz\"\r\nnum = 42\r\n[Section2]\r\nkey=val;notcomment\r\n";
        let decoded = DecodedText::from_bytes(data);
        assert_eq!(decoded.encoding, Encoding::Utf8);
        assert!(decoded.has_bom);

        let mut sec = IniSection::default();
        read_section_from_decoded(&decoded, "variables", &mut sec);
        assert_eq!(sec.get("FOO"), Some("bar baz"));
        assert_eq!(sec.get_int("num", 0), 42);

        let mut sec2 = IniSection::default();
        read_section_from_decoded(&decoded, "Section2", &mut sec2);
        assert_eq!(sec2.get("key"), Some("val;notcomment"));
    }

    #[test]
    fn write_update_and_delete_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("rustymeter_ini_test_{}.ini", std::process::id()));
        let _ = fs::remove_file(&tmp);
        write_key_value(&tmp, "Rainmeter", "Update", "1000").unwrap();
        write_key_value(&tmp, "Rainmeter", "AlphaValue", "255").unwrap();
        write_key_value(&tmp, "Rainmeter", "Update", "500").unwrap();
        assert_eq!(read_value(&tmp, "rainmeter", "update", ""), "500");
        assert_eq!(read_value(&tmp, "Rainmeter", "AlphaValue", ""), "255");
        delete_key(&tmp, "Rainmeter", "AlphaValue").unwrap();
        assert_eq!(read_value(&tmp, "Rainmeter", "AlphaValue", "missing"), "missing");
        delete_section(&tmp, "Rainmeter").unwrap();
        assert!(read_section_names(&tmp).is_empty());
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn decode_utf16le_bom() {
        let src = "[Test]\r\nK=Hello\r\n";
        let mut bytes = vec![0xFFu8, 0xFE];
        for u in src.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let decoded = DecodedText::from_bytes(&bytes);
        assert_eq!(decoded.encoding, Encoding::Utf16Le);
        let mut sec = IniSection::default();
        read_section_from_decoded(&decoded, "Test", &mut sec);
        assert_eq!(sec.get("K"), Some("Hello"));
    }
}
