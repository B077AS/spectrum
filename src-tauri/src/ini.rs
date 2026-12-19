//! Reading and editing a folder's `desktop.ini` without disturbing anything but `IconResource`.
//! Special folders (Documents, Downloads...) already have one with other keys, which must survive.

const SECTION: &str = ".ShellClassInfo";
const KEY: &str = "IconResource";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf16Le,
    Utf8Bom,
    Utf8,
    Ansi,
}

pub fn decode(bytes: &[u8]) -> (String, Encoding) {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return (String::from_utf16_lossy(&units), Encoding::Utf16Le);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return (String::from_utf16_lossy(&units), Encoding::Utf16Le);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(rest).into_owned(), Encoding::Utf8Bom);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_string(), Encoding::Utf8),
        Err(_) => (bytes.iter().map(|&b| b as char).collect(), Encoding::Ansi),
    }
}

pub fn encode(text: &str, enc: Encoding) -> Vec<u8> {
    match enc {
        Encoding::Utf16Le => {
            let mut out = vec![0xFF, 0xFE];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            out
        }
        Encoding::Utf8Bom => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend_from_slice(text.as_bytes());
            out
        }
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Ansi => text.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).collect(),
    }
}

fn section_of(line: &str) -> Option<&str> {
    let t = line.trim();
    (t.starts_with('[') && t.ends_with(']') && t.len() >= 2).then(|| t[1..t.len() - 1].trim())
}

fn key_value(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') || t.starts_with('[') {
        return None;
    }
    let (k, v) = t.split_once('=')?;
    Some((k.trim(), v.trim()))
}

fn is_icon_line(line: &str) -> bool {
    key_value(line).is_some_and(|(k, _)| k.eq_ignore_ascii_case(KEY))
}

pub fn get_icon_resource(text: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines() {
        if let Some(name) = section_of(line) {
            in_section = name.eq_ignore_ascii_case(SECTION);
        } else if in_section && is_icon_line(line) {
            return key_value(line).map(|(_, v)| v.to_string());
        }
    }
    None
}

fn join(lines: Vec<String>) -> String {
    let mut s = lines.join("\r\n");
    if !s.is_empty() {
        s.push_str("\r\n");
    }
    s
}

/// Sets `IconResource=value`, keeping every other line as it was.
pub fn set_icon_resource(text: &str, value: &str) -> String {
    let new_line = format!("{KEY}={value}");
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut section_seen = false;
    let mut done = false;
    for line in text.lines() {
        if let Some(name) = section_of(line) {
            // Leaving our section without having seen the key: add it at the end of the section.
            if in_section && !done {
                out.push(new_line.clone());
                done = true;
            }
            in_section = name.eq_ignore_ascii_case(SECTION);
            section_seen |= in_section;
            out.push(line.to_string());
        } else if in_section && is_icon_line(line) {
            if !done {
                out.push(new_line.clone());
                done = true;
            } // a duplicate key is dropped
        } else {
            out.push(line.to_string());
        }
    }
    if !done {
        if in_section {
            // The section was the last one, and the file ended inside it.
            while out.last().is_some_and(|l| l.trim().is_empty()) {
                out.pop();
            }
            out.push(new_line);
        } else if !section_seen {
            if out.last().is_some_and(|l| !l.trim().is_empty()) {
                out.push(String::new());
            }
            out.push(format!("[{SECTION}]"));
            out.push(new_line);
        }
    }
    join(out)
}

/// Removes `IconResource`, keeping every other line.
pub fn clear_icon_resource(text: &str) -> String {
    let mut in_section = false;
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(name) = section_of(line) {
            in_section = name.eq_ignore_ascii_case(SECTION);
        } else if in_section && is_icon_line(line) {
            continue;
        }
        out.push(line.to_string());
    }
    join(out)
}

/// Nothing left that means anything: no keys at all, only (maybe) an empty `[.ShellClassInfo]`.
pub fn is_blank(text: &str) -> bool {
    text.lines().all(|l| {
        let t = l.trim();
        t.is_empty() || t.starts_with(';') || section_of(l).is_some_and(|n| n.eq_ignore_ascii_case(SECTION))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_a_new_file() {
        let t = set_icon_resource("", r"C:\x\a.ico,0");
        assert_eq!(t, "[.ShellClassInfo]\r\nIconResource=C:\\x\\a.ico,0\r\n");
        assert_eq!(get_icon_resource(&t).as_deref(), Some(r"C:\x\a.ico,0"));
    }

    #[test]
    fn keeps_other_keys_and_replaces_the_icon() {
        let src = "[.ShellClassInfo]\r\nLocalizedResourceName=@%SystemRoot%\\system32\\shell32.dll,-21770\r\nIconResource=%SystemRoot%\\system32\\imageres.dll,-112\r\nIconFile=x\r\n[ViewState]\r\nMode=\r\n";
        let t = set_icon_resource(src, "new.ico,0");
        assert!(t.contains("LocalizedResourceName="));
        assert!(t.contains("IconFile=x"));
        assert!(t.contains("[ViewState]"));
        assert_eq!(get_icon_resource(&t).as_deref(), Some("new.ico,0"));
        assert_eq!(t.matches("IconResource").count(), 1);
    }

    #[test]
    fn adds_the_key_to_an_existing_section_without_it() {
        let t = set_icon_resource("[.ShellClassInfo]\r\nInfoTip=Hi\r\n[ViewState]\r\nMode=\r\n", "a.ico,0");
        assert_eq!(get_icon_resource(&t).as_deref(), Some("a.ico,0"));
        assert!(t.find("IconResource").unwrap() < t.find("[ViewState]").unwrap());
    }

    #[test]
    fn clearing_restores_a_blank_file() {
        let t = set_icon_resource("", "a.ico,0");
        let c = clear_icon_resource(&t);
        assert!(is_blank(&c));
        assert_eq!(get_icon_resource(&c), None);
    }

    #[test]
    fn utf16_round_trip() {
        let (text, enc) = decode(&encode("[.ShellClassInfo]\r\nIconResource=C:\\caf\u{e9}\\a.ico,0\r\n", Encoding::Utf16Le));
        assert_eq!(enc, Encoding::Utf16Le);
        assert_eq!(get_icon_resource(&text).as_deref(), Some("C:\\caf\u{e9}\\a.ico,0"));
    }
}
