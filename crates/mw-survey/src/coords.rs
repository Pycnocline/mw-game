//! 返回可直接给聊天文本切片的 UTF-8 字节区间。成对括号也包含在区间内。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoordSpan {
    pub start: usize,
    pub end: usize,
    pub pos: [i64; 3],
}

fn spaces(s: &str) -> &str {
    s.trim_start_matches([' ', '\t'])
}

fn separator(s: &str) -> Option<&str> {
    let rest = spaces(s);
    if let Some(tail) = rest.strip_prefix(',') {
        Some(spaces(tail))
    } else if rest.len() < s.len() {
        Some(rest)
    } else {
        None
    }
}

fn integer(s: &str) -> Option<(i64, &str)> {
    let unsigned = s.strip_prefix(['-', '+']).unwrap_or(s);
    let n = unsigned.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return None;
    }
    let end = s.len() - unsigned.len() + n;
    Some((s[..end].parse().ok()?, &s[end..]))
}

fn adjacent(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_')
}

fn at(s: &str, start: usize) -> Option<CoordSpan> {
    let rest = &s[start..];
    let (body, close) = match rest.as_bytes()[0] {
        b'[' => (spaces(&rest[1..]), Some(']')),
        b'(' => (spaces(&rest[1..]), Some(')')),
        b'0'..=b'9' | b'-' | b'+' => {
            if start > 0 && adjacent(s.as_bytes()[start - 1]) {
                return None;
            }
            if s[..start]
                .trim_end_matches([' ', '\t'])
                .ends_with(['[', '('])
            {
                return None;
            }
            (rest, None)
        }
        _ => return None,
    };
    let (x, r) = integer(body)?;
    let (y, r) = integer(separator(r)?)?;
    let (z, r) = integer(separator(r)?)?;
    let tail = if let Some(close) = close {
        spaces(r).strip_prefix(close)?
    } else {
        if r.bytes().next().is_some_and(adjacent) || spaces(r).starts_with([')', ']']) {
            return None;
        }
        r
    };
    Some(CoordSpan {
        start,
        end: s.len() - tail.len(),
        pos: [x, y, z],
    })
}

pub fn parse_coords(text: &str) -> Vec<CoordSpan> {
    let mut found = vec![];
    let mut next = 0;
    for (start, _) in text.char_indices() {
        if start < next {
            continue;
        }
        if let Some(span) = at(text, start) {
            next = span.end;
            found.push(span);
        }
    }
    found
}
