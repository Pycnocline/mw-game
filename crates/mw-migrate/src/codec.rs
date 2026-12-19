use crate::{MigrateError, MigrateError::BadOutput, Payload, RegionEntry, Scope};
use std::collections::BTreeSet;

pub fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x01000193)
    })
}
pub fn meta_version(text: &str) -> Option<u32> {
    text.lines()
        .next()?
        .strip_prefix("mw-world-save ")?
        .trim()
        .parse()
        .ok()
}
fn is_runtime_meta(domain: &str) -> bool {
    domain == "runtime-meta"
}

fn is_runtime_domain(domain: &str) -> bool {
    domain.starts_with("base-") || domain.starts_with("base:")
}

fn split_body(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = b.len().checked_sub(4)?;
    Some(b.split_at(end))
}

pub fn version(scope: &Scope, b: &[u8]) -> Option<u32> {
    match scope {
        Scope::Meta => meta_version(std::str::from_utf8(b.split(|&x| x == b'\n').next()?).ok()?),
        Scope::State(domain) => {
            let (body, _) = split_body(b)?;
            let rest = body.strip_prefix(b"MWST")?;
            if is_runtime_meta(domain) || is_runtime_domain(domain) {
                Some(u32::from_le_bytes(rest.get(..4)?.try_into().ok()?))
            } else {
                Some(u32::from(*rest.first()?))
            }
        }
        Scope::Region => {
            let (body, _) = split_body(b)?;
            let rest = body.strip_prefix(b"MWRG")?;
            Some(u32::from_le_bytes(rest.get(..4)?.try_into().ok()?))
        }
    }
}

fn word(b: &mut &[u8]) -> Result<[u8; 4], MigrateError> {
    let (bytes, rest) = b.split_at_checked(4).ok_or(BadOutput)?;
    *b = rest;
    bytes.try_into().map_err(|_| BadOutput)
}

fn parse_region(mut b: &[u8]) -> Result<Vec<RegionEntry>, MigrateError> {
    let count = u32::from_le_bytes(word(&mut b)?);
    let mut entries = Vec::new();
    let mut positions = BTreeSet::new();
    for _ in 0..count {
        let mut pos = [0; 3];
        for v in &mut pos {
            *v = i32::from_le_bytes(word(&mut b)?)
        }
        if !positions.insert(pos) {
            return Err(BadOutput);
        }
        let len = u32::from_le_bytes(word(&mut b)?) as usize;
        let (data, rest) = b.split_at_checked(len).ok_or(BadOutput)?;
        entries.push(RegionEntry {
            pos,
            data: data.to_vec(),
        });
        b = rest;
    }
    if !b.is_empty() {
        return Err(BadOutput);
    }
    Ok(entries)
}
pub fn decode(scope: &Scope, b: &[u8]) -> Result<Payload, MigrateError> {
    if matches!(scope, Scope::Meta) {
        let v = version(scope, b).ok_or(BadOutput)?;
        let text = std::str::from_utf8(b).map_err(|_| BadOutput)?;
        if v == mw_save::FORMAT_VERSION {
            mw_save::WorldMeta::from_text(text).map_err(|_| BadOutput)?;
        } else {
            // Preserve unknown lines while validating the common header and tables.
            let (_, body) = text.split_once('\n').ok_or(BadOutput)?;
            let normalized = format!("mw-world-save {}\n{body}", mw_save::FORMAT_VERSION);
            mw_save::WorldMeta::from_text(&normalized).map_err(|_| BadOutput)?;
        }
        return Ok(Payload::Meta(text.into()));
    }
    let (body, tail) = split_body(b).ok_or(BadOutput)?;
    if checksum(body).to_le_bytes() != tail {
        return Err(BadOutput);
    }
    match scope {
        Scope::State(domain) => {
            let rest = body.strip_prefix(b"MWST").ok_or(BadOutput)?;
            if rest.is_empty() {
                return Ok(Payload::State(Vec::new()));
            }
            if is_runtime_meta(domain) {
                let mut cursor = rest;
                let _v = word(&mut cursor)?;
                Ok(Payload::State(cursor.to_vec()))
            } else if is_runtime_domain(domain) {
                let mut cursor = rest;
                let _v = u32::from_le_bytes(word(&mut cursor)?);
                let len = u32::from_le_bytes(word(&mut cursor)?) as usize;
                let (data, trailing) = cursor.split_at_checked(len).ok_or(BadOutput)?;
                if !trailing.is_empty() {
                    return Err(BadOutput);
                }
                Ok(Payload::State(data.to_vec()))
            } else {
                Ok(Payload::State(rest.to_vec()))
            }
        }
        Scope::Region => {
            let rest = body.strip_prefix(b"MWRG").ok_or(BadOutput)?;
            let mut cursor = rest;
            let _v = word(&mut cursor)?;
            Ok(Payload::Region(parse_region(cursor)?))
        }
        Scope::Meta => Err(BadOutput),
    }
}
pub fn encode(scope: &Scope, v: u32, payload: Payload) -> Result<Vec<u8>, MigrateError> {
    let mut out = Vec::new();
    match (scope, payload) {
        (Scope::Meta, Payload::Meta(text)) if meta_version(&text) == Some(v) => {
            return Ok(text.into_bytes())
        }
        (Scope::State(domain), Payload::State(b)) if is_runtime_meta(domain) => {
            out.extend(b"MWST");
            out.extend(v.to_le_bytes());
            out.extend(b);
        }
        (Scope::State(domain), Payload::State(b)) if is_runtime_domain(domain) => {
            let len = u32::try_from(b.len()).map_err(|_| BadOutput)?;
            out.extend(b"MWST");
            out.extend(v.to_le_bytes());
            out.extend(len.to_le_bytes());
            out.extend(b);
        }
        (Scope::State(_), Payload::State(b)) if b.first().map(|x| u32::from(*x)) == Some(v) => {
            out.extend(b"MWST");
            out.extend(b)
        }
        (Scope::Region, Payload::Region(entries)) => {
            let size = |n| {
                u32::try_from(n)
                    .map(u32::to_le_bytes)
                    .map_err(|_| BadOutput)
            };
            out.extend(b"MWRG");
            out.extend(v.to_le_bytes());
            out.extend(size(entries.len())?);
            for entry in entries {
                for x in entry.pos {
                    out.extend(x.to_le_bytes())
                }
                out.extend(size(entry.data.len())?);
                out.extend(entry.data)
            }
        }
        _ => return Err(BadOutput),
    }
    out.extend(checksum(&out).to_le_bytes());
    Ok(out)
}
