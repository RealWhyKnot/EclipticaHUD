const ECLIPTICA_WORLD_ID: &str = "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd";
const MAX_FIELD_LEN: usize = 32;
const MAX_STRING_SCAN: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorldMeta {
    pub version: u32,
    pub updated_at: String,
    pub label: String,
}

impl WorldMeta {
    pub(crate) fn format_message(&self) -> String {
        format!(
            "ECLIPTICA_META version={} updated={} label={}",
            self.version, self.updated_at, self.label
        )
    }
}

pub(crate) fn parse(raw: &str) -> Option<WorldMeta> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('{') || !might_be_ecliptica(trimmed) {
        return None;
    }
    let world_start = find_world_object(trimmed)?;
    parse_world_fields(trimmed, world_start)
}

pub(crate) fn parse_line(raw: &str) -> Option<String> {
    parse(raw).map(|meta| meta.format_message())
}

fn might_be_ecliptica(line: &str) -> bool {
    line.contains(ECLIPTICA_WORLD_ID) || line.contains("Ecliptica")
}

fn skip_ws(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    index
}

fn read_string(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'"' {
            return Some((out, index + 1));
        }
        if byte == b'\\' {
            index += 1;
            let esc = *bytes.get(index)?;
            match esc {
                b'"' | b'\\' | b'/' => {
                    if out.len() < MAX_STRING_SCAN {
                        out.push(char::from(esc));
                    }
                    index += 1;
                }
                b'n' => {
                    if out.len() < MAX_STRING_SCAN {
                        out.push('\n');
                    }
                    index += 1;
                }
                b'r' => {
                    if out.len() < MAX_STRING_SCAN {
                        out.push('\r');
                    }
                    index += 1;
                }
                b't' => {
                    if out.len() < MAX_STRING_SCAN {
                        out.push('\t');
                    }
                    index += 1;
                }
                b'b' | b'f' => {
                    index += 1;
                }
                b'u' => {
                    let hex = text.get(index + 1..index + 5)?;
                    if let Ok(code) = u32::from_str_radix(hex, 16)
                        && let Some(ch) = char::from_u32(code)
                        && out.len() < MAX_STRING_SCAN
                    {
                        out.push(ch);
                    }
                    index += 5;
                }
                _ => return None,
            }
        } else {
            let ch = text[index..].chars().next()?;
            if out.len() < MAX_STRING_SCAN {
                out.push(ch);
            }
            index += ch.len_utf8();
        }
    }
    None
}

fn skip_string(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => return Some(index + 1),
            b'\\' => index += 2,
            _ => index += 1,
        }
    }
    None
}

fn skip_value(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let index = skip_ws(bytes, start);
    match *bytes.get(index)? {
        b'"' => skip_string(bytes, index),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut cursor = index;
            while cursor < bytes.len() {
                match bytes[cursor] {
                    b'"' => cursor = skip_string(bytes, cursor)?,
                    b'{' | b'[' => {
                        depth += 1;
                        cursor += 1;
                    }
                    b'}' | b']' => {
                        depth -= 1;
                        cursor += 1;
                        if depth == 0 {
                            return Some(cursor);
                        }
                    }
                    _ => cursor += 1,
                }
            }
            None
        }
        _ => {
            let mut cursor = index;
            while let Some(&byte) = bytes.get(cursor) {
                if matches!(byte, b',' | b'}' | b']') || byte.is_ascii_whitespace() {
                    break;
                }
                cursor += 1;
            }
            (cursor > index).then_some(cursor)
        }
    }
}

fn open_object(bytes: &[u8], start: usize) -> Option<usize> {
    let mut cursor = skip_ws(bytes, start);
    if bytes.get(cursor) != Some(&b'{') {
        return None;
    }
    cursor += 1;
    if bytes.get(skip_ws(bytes, cursor)) == Some(&b'{') {
        cursor = skip_ws(bytes, cursor) + 1;
    }
    Some(cursor)
}

fn find_world_object(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut cursor = open_object(bytes, 0)?;
    loop {
        cursor = skip_ws(bytes, cursor);
        match *bytes.get(cursor)? {
            b'}' => return None,
            b',' => {
                cursor += 1;
                continue;
            }
            _ => {}
        }
        let (key, next) = read_string(text, cursor)?;
        cursor = skip_ws(bytes, next);
        if bytes.get(cursor) != Some(&b':') {
            return None;
        }
        cursor = skip_ws(bytes, cursor + 1);
        if key == "world" {
            return open_object(bytes, cursor);
        }
        cursor = skip_value(text, cursor)?;
    }
}

fn parse_world_fields(text: &str, start: usize) -> Option<WorldMeta> {
    let bytes = text.as_bytes();
    let mut cursor = start;
    let mut version: Option<u32> = None;
    let mut updated_at = String::new();
    let mut label = String::new();
    let mut is_ecliptica = false;
    loop {
        cursor = skip_ws(bytes, cursor);
        match *bytes.get(cursor)? {
            b'}' => break,
            b',' => {
                cursor += 1;
                continue;
            }
            _ => {}
        }
        let (key, next) = read_string(text, cursor)?;
        cursor = skip_ws(bytes, next);
        if bytes.get(cursor) != Some(&b':') {
            return None;
        }
        cursor = skip_ws(bytes, cursor + 1);
        match key.as_str() {
            "id" => {
                let (value, end) = read_string(text, cursor)?;
                is_ecliptica |= value == ECLIPTICA_WORLD_ID;
                cursor = end;
            }
            "name" => {
                let (value, end) = read_string(text, cursor)?;
                is_ecliptica |= value.starts_with("Ecliptica");
                cursor = end;
            }
            "version" => {
                let end = skip_value(text, cursor)?;
                version = text[cursor..end].trim().parse::<u32>().ok();
                cursor = end;
            }
            "updated_at" => {
                let (value, end) = read_string(text, cursor)?;
                updated_at = clean_updated_at(&value);
                cursor = end;
            }
            "description" => {
                let (value, end) = read_string(text, cursor)?;
                label = extract_label(&value);
                cursor = end;
            }
            _ => cursor = skip_value(text, cursor)?,
        }
    }
    if !is_ecliptica {
        return None;
    }
    Some(WorldMeta {
        version: version?,
        updated_at,
        label,
    })
}

fn clean_updated_at(value: &str) -> String {
    value
        .chars()
        .take_while(|character| {
            character.is_ascii_digit() || matches!(character, 'T' | 'Z' | ':' | '.' | '+' | '-')
        })
        .take(MAX_FIELD_LEN)
        .collect()
}

pub(crate) fn extract_label(description: &str) -> String {
    for (index, character) in description.char_indices() {
        if character != 'v' {
            continue;
        }
        if description[..index]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
        {
            continue;
        }
        let rest = &description[index + 1..];
        let mut chars = rest.chars().peekable();
        let mut token = String::from('v');
        let mut major_digits = 0usize;
        while let Some(&digit) = chars.peek() {
            if !digit.is_ascii_digit() {
                break;
            }
            token.push(digit);
            chars.next();
            major_digits += 1;
        }
        if major_digits == 0 {
            continue;
        }
        let Some(sep) = chars.next() else {
            continue;
        };
        if sep != '.' && sep != '\u{2024}' {
            continue;
        }
        token.push('.');
        let mut minor_digits = 0usize;
        while let Some(&digit) = chars.peek() {
            if !digit.is_ascii_digit() {
                break;
            }
            token.push(digit);
            chars.next();
            minor_digits += 1;
        }
        if minor_digits == 0 {
            continue;
        }
        if chars.peek() == Some(&'.') {
            let mut look = chars.clone();
            look.next();
            if look.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
                token.push('.');
                while let Some(&digit) = chars.peek() {
                    if !digit.is_ascii_digit() {
                        break;
                    }
                    token.push(digit);
                    chars.next();
                }
            }
        }
        return token.chars().take(MAX_FIELD_LEN).collect();
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_double_and_single_braced_ecliptica_metadata() {
        let double = r#"{{"accessType":"public","world":{{"authorId":"usr_secret","creatorId":"usr_secret2","description":"v0․61（test build）","hidden":true,"id":"wrld_0fb88df3-2057-4c2f-8e06-e948864378fd","name":"Ecliptica - Demo Playtest","nonce":"secret_nonce","ownerId":"usr_owner","unityPackages":[{{"assetVersion":4,"updated_at":"1999-01-01T00:00:00Z"}}],"updated_at":"2026-11-02T22:26:02.207Z","version":54}},"worldId":"wrld_0fb88df3-2057-4c2f-8e06-e948864378fd","instanceId":"12345~hidden(usr_host)"}}"#;
        let meta = parse(double).unwrap();
        assert_eq!(
            meta,
            WorldMeta {
                version: 54,
                updated_at: "2026-11-02T22:26:02.207Z".to_string(),
                label: "v0.61".to_string(),
            }
        );
        let line = meta.format_message();
        assert_eq!(
            line,
            "ECLIPTICA_META version=54 updated=2026-11-02T22:26:02.207Z label=v0.61"
        );
        assert!(!line.contains("usr_"));
        assert!(!line.contains("secret"));

        let single = r#"{"world":{"description":"Patch v1.2.3\u2024alpha","name":"Ecliptica","updated_at":"2026-11-03T01:02:03Z","version":55}}"#;
        assert_eq!(
            parse(single),
            Some(WorldMeta {
                version: 55,
                updated_at: "2026-11-03T01:02:03Z".to_string(),
                label: "v1.2.3".to_string(),
            })
        );
    }

    #[test]
    fn rejects_non_ecliptica_and_strips_unsafe_characters() {
        let other = r#"{{"world":{{"name":"Sky Dream","updated_at":"2026-11-02T22:26:02.207Z","version":12}},"worldId":"wrld_other"}}"#;
        assert_eq!(parse(other), None);
        let outside = r#"{"world":{"name":"Sky Dream","updated_at":"2026-11-02T22:26:02.207Z","version":12},"extra":"Ecliptica"}"#;
        assert_eq!(parse(outside), None);
        let noisy = r#"{"world":{"description":"no version here","name":"Ecliptica","updated_at":"2026-11-02T22:26:02Z usr_leak","version":9}}"#;
        let meta = parse(noisy).unwrap();
        assert_eq!(meta.version, 9);
        assert_eq!(meta.updated_at, "2026-11-02T22:26:02Z");
        assert_eq!(meta.label, "");
    }

    #[test]
    fn extract_label_requires_boundary_before_v() {
        assert_eq!(extract_label("Rev2.0"), "");
        assert_eq!(extract_label("Rev2.0 build v2.0"), "v2.0");
        assert_eq!(extract_label("(v0.61)"), "v0.61");
    }
}
