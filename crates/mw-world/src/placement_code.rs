//! 放置环境的一字节编码：动作请求只带这一个字节，各宿主据此选出同一个状态族变体。
//!
//! 编码：低 2 位是水平朝向（+x、-x、+z、-z），第 2、3 位是垂直视线（0 无、1 向上看、
//! 2 向下看，3 不合法），高 4 位是点击点高度的十五分之几。`0xFF` 表示“不带环境”，
//! 按手持方块原样放。命中面不进编码，由请求里的面编号给出。

use crate::state::{placement_index, Placement, StateInfo};
use crate::{BlockId, Face};

/// 不带放置环境：按手持方块原样放。
pub const LOOK_NONE: u8 = 0xFF;

const HORIZONTAL: [Face; 4] = [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ];

impl Placement {
    /// 编码成一个字节。水平朝向不是四个水平面之一时按 +x 处理。
    pub fn to_code(&self) -> u8 {
        let h = HORIZONTAL
            .iter()
            .position(|f| *f == self.horizontal)
            .unwrap_or(0) as u8;
        let v = match self.vertical {
            None => 0,
            Some(Face::PosY) => 1,
            Some(_) => 2,
        };
        let y = (self.hit_y.clamp(0.0, 1.0) * 15.0).round() as u8;
        h | (v << 2) | (y << 4)
    }

    /// 解码，`hit_face` 取自请求的面编号。不合法的编码返回 `None`。
    pub fn from_code(code: u8, hit_face: Face) -> Option<Self> {
        let vertical = match (code >> 2) & 3 {
            0 => None,
            1 => Some(Face::PosY),
            2 => Some(Face::NegY),
            _ => return None,
        };
        Some(Self {
            horizontal: HORIZONTAL[usize::from(code & 3)],
            vertical,
            hit_face,
            hit_y: f32::from(code >> 4) / 15.0,
        })
    }

    /// 量化成编码能表达的精度，让界面选变体和别处按编码选变体得到同一个结果。
    pub fn quantized(self) -> Self {
        Self::from_code(self.to_code(), self.hit_face).unwrap_or(self)
    }
}

/// 按面编号（0..=5，顺序同 [`Face::ALL`]）和放置编码选出变体。`state` 是 `id` 的状态族位置，
/// 不属于状态族的方块、或编码为 [`LOOK_NONE`] 时原样返回；编码或面编号不合法返回 `None`。
pub fn placed_variant(
    state: Option<StateInfo>,
    id: BlockId,
    face: u8,
    look: u8,
) -> Option<BlockId> {
    if look == LOOK_NONE {
        return Some(id);
    }
    let hit_face = *Face::ALL.get(usize::from(face))?;
    let placement = Placement::from_code(look, hit_face)?;
    let Some(st) = state else {
        return Some(id);
    };
    let index = placement_index(st.kind, &placement);
    Some(if index < st.kind.variants() {
        BlockId(st.first.0 + u32::from(index))
    } else {
        id
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StateKind;

    fn at(horizontal: Face, vertical: Option<Face>, hit_face: Face, hit_y: f32) -> Placement {
        Placement {
            horizontal,
            vertical,
            hit_face,
            hit_y,
        }
    }

    #[test]
    fn codes_round_trip_and_quantizing_is_stable() {
        for h in HORIZONTAL {
            for v in [None, Some(Face::PosY), Some(Face::NegY)] {
                for step in 0..=15u8 {
                    let p = at(h, v, Face::PosX, f32::from(step) / 15.0);
                    let back = Placement::from_code(p.to_code(), Face::PosX).unwrap();
                    assert_eq!((back.horizontal, back.vertical), (h, v));
                    assert_eq!(back.to_code(), p.to_code());
                }
            }
        }
        let raw = at(Face::NegZ, None, Face::PosX, 0.5);
        assert!(
            raw.quantized().hit_y >= 0.5,
            "正好一半取上半，与未量化时一致"
        );
        assert_eq!(
            Placement::from_code(LOOK_NONE, Face::PosX).map(|_| ()),
            None
        );
    }

    #[test]
    fn the_variant_matches_the_registry_rule() {
        let slab = StateInfo {
            first: BlockId(40),
            kind: StateKind::Slab,
            index: 0,
        };
        let top = at(Face::PosX, None, Face::PosX, 0.9).to_code();
        let bottom = at(Face::PosX, None, Face::PosX, 0.1).to_code();
        assert_eq!(
            placed_variant(Some(slab), BlockId(40), 0, top),
            Some(BlockId(41))
        );
        assert_eq!(
            placed_variant(Some(slab), BlockId(40), 0, bottom),
            Some(BlockId(40))
        );
        assert_eq!(placed_variant(None, BlockId(7), 0, top), Some(BlockId(7)));
        assert_eq!(
            placed_variant(Some(slab), BlockId(40), 0, LOOK_NONE),
            Some(BlockId(40))
        );
        assert_eq!(placed_variant(Some(slab), BlockId(40), 9, top), None);
        assert_eq!(placed_variant(Some(slab), BlockId(40), 0, 0b1100), None);
    }
}
