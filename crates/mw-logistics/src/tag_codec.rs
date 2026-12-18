//! Byte encoding of the tag map and the tag look table, for saving.
//!
//! This crate does not know the save format or its crate. The holder of the
//! tables wraps these bytes in whatever container the save system uses. Every
//! blob starts with a format version byte. Decoding builds a new value and never
//! panics on bad input: truncated data, an unknown version, bad UTF-8, a name
//! over the limit or tag 0 all return a message, and the caller keeps what it had.

use crate::tag::{Tag, TagMap};
use crate::tag_look::{TagLook, TagLooks, NAME_MAX};
use mw_world::BlockPos;

/// Format version written first in every blob.
pub const VERSION: u8 = 1;

/// Tag map as bytes: version, count (u32), then `x y z` (i32) and tag (u16) per cell, ascending.
pub fn encode_tags(tags: &TagMap) -> Vec<u8> {
    let cells: Vec<_> = tags.entries().collect();
    let mut out = vec![VERSION];
    out.extend_from_slice(&(cells.len() as u32).to_le_bytes());
    for (p, t) in cells {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&t.to_le_bytes());
    }
    out
}

/// Reads a tag map written by [`encode_tags`].
pub fn decode_tags(bytes: &[u8]) -> Result<TagMap, String> {
    let mut r = Reader::new(bytes)?;
    let n = r.u32()?;
    let mut map = TagMap::default();
    for _ in 0..n {
        let p = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
        let t: Tag = r.u16()?;
        if t == 0 {
            return Err("标签 0 不应被存下".into());
        }
        map.set(p, t);
    }
    r.finish()?;
    Ok(map)
}

/// Look table as bytes: version, count (u32), then per tag: tag (u16), name
/// length (u8) and UTF-8 bytes, icon flag (u8) and u16, colour flag (u8) and u8.
pub fn encode_looks(looks: &TagLooks) -> Vec<u8> {
    let rows: Vec<_> = looks.entries().collect();
    let mut out = vec![VERSION];
    out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for (tag, l) in rows {
        out.extend_from_slice(&tag.to_le_bytes());
        let name = l.name.as_bytes();
        out.push(name.len() as u8);
        out.extend_from_slice(name);
        match l.icon {
            Some(i) => {
                out.push(1);
                out.extend_from_slice(&i.to_le_bytes());
            }
            None => out.push(0),
        }
        match l.color {
            Some(c) => out.extend_from_slice(&[1, c]),
            None => out.push(0),
        }
    }
    out
}

/// Reads a look table written by [`encode_looks`].
pub fn decode_looks(bytes: &[u8]) -> Result<TagLooks, String> {
    let mut r = Reader::new(bytes)?;
    let n = r.u32()?;
    let mut looks = TagLooks::default();
    for _ in 0..n {
        let tag: Tag = r.u16()?;
        let len = usize::from(r.u8()?);
        let name = std::str::from_utf8(r.take(len)?)
            .map_err(|_| "名称不是合法的文字".to_string())?
            .to_string();
        let icon = if r.u8()? == 1 { Some(r.u16()?) } else { None };
        let color = if r.u8()? == 1 { Some(r.u8()?) } else { None };
        if name.chars().count() > NAME_MAX {
            return Err("名称过长".into());
        }
        looks
            .set(tag, TagLook { name, icon, color })
            .map_err(|e| format!("标签外观不合法：{e:?}"))?;
    }
    r.finish()?;
    Ok(looks)
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self, String> {
        match bytes.split_first() {
            Some((&VERSION, rest)) => Ok(Self { rest }),
            Some((v, _)) => Err(format!("不认识的版本 {v}")),
            None => Err("数据为空".into()),
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.rest.len() < n {
            return Err("数据被截断".into());
        }
        let (head, tail) = self.rest.split_at(n);
        self.rest = tail;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn finish(&self) -> Result<(), String> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err("末尾有多余的数据".into())
        }
    }
}
