//! 标签段，随在途货回复一起下发：`空闲号 u16 · 外观数 u16 · 每个 [号 u16 · 图标 i32 · 颜色 i16 ·
//! 名称长 u8 · 名称] · 格数 u16 · 每格 [格 3×i32 · 号 u16]`，小端；图标、颜色 -1 表示没选。

use anyhow::{ensure, Context, Result};
use mw_factory_host::{LabelMarks, TagLook, MAX_LABEL_CELLS, MAX_LABEL_LOOKS};

/// 名称最多 24 个字符，每个最多 4 字节。
const MAX_NAME_BYTES: usize = 96;
pub(super) const MAX_LABEL_BYTES: usize =
    6 + MAX_LABEL_LOOKS * (9 + MAX_NAME_BYTES) + MAX_LABEL_CELLS * 14;

pub(super) fn encode_labels(m: &LabelMarks) -> Vec<u8> {
    let mut out = m.free.to_le_bytes().to_vec();
    let looks = &m.looks[..m.looks.len().min(MAX_LABEL_LOOKS)];
    out.extend((looks.len() as u16).to_le_bytes());
    for (tag, look) in looks {
        out.extend(tag.to_le_bytes());
        out.extend(look.icon.map_or(-1, i32::from).to_le_bytes());
        out.extend(look.color.map_or(-1, i16::from).to_le_bytes());
        let name = look.name.as_bytes();
        let name = &name[..name.len().min(MAX_NAME_BYTES)];
        out.push(name.len() as u8);
        out.extend(name);
    }
    let cells = &m.cells[..m.cells.len().min(MAX_LABEL_CELLS)];
    out.extend((cells.len() as u16).to_le_bytes());
    for (cell, tag) in cells {
        cell.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(tag.to_le_bytes());
    }
    out
}

fn take<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N]> {
    let (head, tail) = rest.split_first_chunk::<N>().context("truncated labels")?;
    let head = *head;
    *rest = tail;
    Ok(head)
}

/// 返回标签数据和剩下的字节。
pub(super) fn decode_labels(mut rest: &[u8]) -> Result<(LabelMarks, &[u8])> {
    let r = &mut rest;
    let free = u16::from_le_bytes(take(r)?);
    let n = usize::from(u16::from_le_bytes(take(r)?));
    ensure!(n <= MAX_LABEL_LOOKS, "too many tag looks");
    let mut looks = Vec::with_capacity(n);
    for _ in 0..n {
        let tag = u16::from_le_bytes(take(r)?);
        let icon = u16::try_from(i32::from_le_bytes(take(r)?)).ok();
        let color = u8::try_from(i16::from_le_bytes(take(r)?)).ok();
        let [len] = take(r)?;
        let len = usize::from(len);
        ensure!(r.len() >= len, "truncated tag name");
        let (name, tail) = r.split_at(len);
        *r = tail;
        let name = std::str::from_utf8(name)?.to_owned();
        looks.push((tag, TagLook { name, icon, color }));
    }
    let n = usize::from(u16::from_le_bytes(take(r)?));
    ensure!(n <= MAX_LABEL_CELLS, "too many tagged cells");
    let mut cells = Vec::with_capacity(n);
    for _ in 0..n {
        let mut cell = [0; 3];
        for v in &mut cell {
            *v = i32::from_le_bytes(take(r)?);
        }
        cells.push((cell, u16::from_le_bytes(take(r)?)));
    }
    Ok((LabelMarks { free, looks, cells }, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_survive_the_wire_and_truncation_is_rejected() {
        let look = TagLook {
            name: "铁线".into(),
            icon: None,
            color: Some(4),
        };
        let marks = LabelMarks {
            free: 3,
            looks: vec![(2, look)],
            cells: vec![([1, -2, 3], 2)],
        };
        let mut bytes = encode_labels(&marks);
        bytes.push(9);
        assert_eq!(decode_labels(&bytes).unwrap(), (marks, &[9u8][..]));
        assert!(decode_labels(&bytes[..8]).is_err());
    }
}
