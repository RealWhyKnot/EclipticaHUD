pub(crate) fn trim_start(input: &str) -> &str {
    input.trim_start_matches([' ', '\t', '\r', '\n'])
}

pub(crate) fn parse_string(input: &str) -> Option<(String, usize)> {
    let rest = input.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((offset, character)) = chars.next() {
        match character {
            '"' => return Some((out, offset + 2)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        hex.push(chars.next()?.1);
                    }
                    let code = u32::from_str_radix(&hex, 16).ok()?;
                    if (0xD800..=0xDBFF).contains(&code) {
                        if chars.next()?.1 != '\\' || chars.next()?.1 != 'u' {
                            return None;
                        }
                        let mut low_hex = String::with_capacity(4);
                        for _ in 0..4 {
                            low_hex.push(chars.next()?.1);
                        }
                        let low = u32::from_str_radix(&low_hex, 16).ok()?;
                        if !(0xDC00..=0xDFFF).contains(&low) {
                            return None;
                        }
                        let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                        out.push(char::from_u32(combined)?);
                    } else {
                        out.push(char::from_u32(code)?);
                    }
                }
                other => out.push(other),
            },
            character => out.push(character),
        }
    }
    None
}

pub(crate) fn skip_value(input: &str) -> Option<usize> {
    let trimmed = trim_start(input);
    let lead = input.len() - trimmed.len();
    let first = *trimmed.as_bytes().first()?;
    let span = match first {
        b'"' => parse_string(trimmed)?.1,
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut is_in_string = false;
            let mut is_escaped = false;
            let mut end = None;
            for (index, byte) in trimmed.bytes().enumerate() {
                if is_in_string {
                    if is_escaped {
                        is_escaped = false;
                    } else if byte == b'\\' {
                        is_escaped = true;
                    } else if byte == b'"' {
                        is_in_string = false;
                    }
                } else if byte == b'"' {
                    is_in_string = true;
                } else if matches!(byte, b'{' | b'[') {
                    depth += 1;
                } else if matches!(byte, b'}' | b']') {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(index + 1);
                        break;
                    }
                }
            }
            end?
        }
        _ => {
            let len = trimmed
                .bytes()
                .take_while(|byte| {
                    !matches!(byte, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
                })
                .count();
            if len == 0 {
                return None;
            }
            len
        }
    };
    Some(lead + span)
}

pub(crate) fn object_value_slice<'body>(object: &'body str, key: &str) -> Option<&'body str> {
    let mut rest = trim_start(object).strip_prefix('{')?;
    loop {
        rest = trim_start(rest);
        if rest.starts_with('}') {
            return None;
        }
        let (field, consumed) = parse_string(rest)?;
        rest = trim_start(&rest[consumed..]).strip_prefix(':')?;
        let value_start = trim_start(rest);
        let value_len = skip_value(value_start)?;
        if field == key {
            return Some(&value_start[..value_len]);
        }
        rest = trim_start(&value_start[value_len..]).strip_prefix(',')?;
    }
}

const MAX_DEPTH: usize = 32;

fn find_value<'body>(
    value: &'body str,
    key: &str,
    want_object: bool,
    depth: usize,
) -> Option<&'body str> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let trimmed = trim_start(value);
    if trimmed.starts_with('{') {
        if let Some(found) = object_value_slice(trimmed, key) {
            let found_trimmed = trim_start(found);
            let matches_kind = if want_object {
                found_trimmed.starts_with('{')
            } else {
                found_trimmed.starts_with('"')
            };
            if matches_kind {
                return Some(found_trimmed);
            }
        }
        let mut rest = trimmed.strip_prefix('{')?;
        loop {
            rest = trim_start(rest);
            if rest.starts_with('}') {
                return None;
            }
            let (_, consumed) = parse_string(rest)?;
            rest = trim_start(&rest[consumed..]).strip_prefix(':')?;
            let value_start = trim_start(rest);
            let value_len = skip_value(value_start)?;
            let slice = &value_start[..value_len];
            if let Some(nested) = find_value(slice, key, want_object, depth + 1) {
                return Some(nested);
            }
            rest = trim_start(&value_start[value_len..]).strip_prefix(',')?;
        }
    }
    if let Some(mut rest) = trimmed.strip_prefix('[') {
        loop {
            rest = trim_start(rest);
            if rest.starts_with(']') {
                return None;
            }
            let item_len = skip_value(rest)?;
            if let Some(nested) = find_value(&rest[..item_len], key, want_object, depth + 1) {
                return Some(nested);
            }
            rest = trim_start(&rest[item_len..]).strip_prefix(',')?;
        }
    }
    None
}

pub(crate) fn json_object_slice<'body>(body: &'body str, key: &str) -> Option<&'body str> {
    find_value(body, key, true, 0)
}

pub(crate) fn json_str(body: &str, key: &str) -> Option<String> {
    let slice = find_value(body, key, false, 0)?;
    parse_string(slice).map(|(value, _)| value)
}
