//! `MWG1` 回复开头的机器进出面段：`数量 u32 · 每台 [格 3×i32 · 打包值 u16]`，小端。
//! 段后面紧接在途货段。

use anyhow::{ensure, Result};
use mw_factory_host::FaceMark;

/// 回复里最多带的机器数。
pub const MAX_FACES: usize = 512;
const ENTRY: usize = 14;
pub(crate) const MAX_FACE_BYTES: usize = 4 + MAX_FACES * ENTRY;

/// 编码为规范小端字节，超出上限的部分丢掉。
pub fn encode_faces(marks: &[FaceMark]) -> Vec<u8> {
    let marks = &marks[..marks.len().min(MAX_FACES)];
    let mut out = Vec::with_capacity(4 + marks.len() * ENTRY);
    out.extend_from_slice(&(marks.len() as u32).to_le_bytes());
    for m in marks {
        for v in m.cell {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&m.faces.to_le_bytes());
    }
    out
}

/// 解出进出面段，返回它和后面剩下的字节；拒绝超量与截断。
pub fn decode_faces(bytes: &[u8]) -> Result<(Vec<FaceMark>, &[u8])> {
    ensure!(bytes.len() >= 4, "truncated face section");
    let n = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
    ensure!(n <= MAX_FACES, "too many face marks");
    let end = 4 + n * ENTRY;
    ensure!(bytes.len() >= end, "truncated face section");
    let mut out = Vec::with_capacity(n);
    for raw in bytes[4..end].chunks_exact(ENTRY) {
        let mut cell = [0; 3];
        for (v, b) in cell.iter_mut().zip(raw.chunks_exact(4)) {
            *v = i32::from_le_bytes(b.try_into()?);
        }
        let faces = u16::from_le_bytes(raw[12..].try_into()?);
        out.push(FaceMark { cell, faces });
    }
    Ok((out, &bytes[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_round_trip_and_leave_the_cargo_bytes() {
        let marks = vec![FaceMark {
            cell: [-3, 64, 9],
            faces: 0b10_01,
        }];
        let mut bytes = encode_faces(&marks);
        bytes.extend_from_slice(&[7, 8]);
        let (got, rest) = decode_faces(&bytes).unwrap();
        assert_eq!((got, rest), (marks, &[7u8, 8][..]));
        assert!(decode_faces(&bytes[..10]).is_err());
    }
}
