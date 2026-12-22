//! 贴装物（火把）的朝向：一族五个变体，编号就是“靠着哪一面”。
//!
//! 0..=3 贴在北、东、南、西面的墙上（支撑它的方块在那一侧），4 立在下方的地面上。
//! 变体名为 `base:torch_north`（0）、`base:torch_east`、`_south`、`_west`、`_floor`，
//! 旧存档里的 `base:torch`（那时只有一种、立在地上）读档时换成 `_floor`，见 [`crate::names`]，
//! 资源包里每个变体各写一份模型。需要支撑的方块被挖走支撑时由 [`crate::support`] 掉落。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::Face;
use crate::state::{Placement, StateKind};

/// 变体的方块名：贴装物与吊挂物用下划线（资源包可单独给模型），其余族用冒号（资源包的键只允许一个冒号）。
pub(crate) fn variant_name(kind: StateKind, base: &str, label: &str) -> String {
    if kind == StateKind::Mounted {
        return format!("{}_{label}", base.strip_suffix("_north").unwrap_or(base));
    }
    if kind == StateKind::Hanging {
        return format!("{base}_{label}");
    }
    format!("{base}:{label}")
}

/// 放置时选哪个变体：点在侧面上，就贴在被点的那一格上（支撑在被点面的反方向）；
/// 点在顶面上，立在地面；点在底面（天花板）上，贴在玩家面对的那面墙上，没有墙时立不住。
pub(crate) fn index(p: &Placement) -> u8 {
    match p.hit_face {
        Face::PosY => 4,
        Face::NegY => face_index(p.horizontal),
        side => face_index(side.opposite()),
    }
}

fn face_index(f: Face) -> u8 {
    match f {
        Face::NegZ => 0,
        Face::PosX => 1,
        Face::PosZ => 2,
        _ => 3,
    }
}

/// 方块 `id` 靠着哪个方向的邻格站住。不属于贴装族的方块都靠下方。
pub fn support_face(reg: &dyn BlockRegistry, id: BlockId) -> Face {
    match reg.state(id) {
        Some(s) if s.kind == StateKind::Mounted => match s.index {
            0 => Face::NegZ,
            1 => Face::PosX,
            2 => Face::PosZ,
            3 => Face::NegX,
            _ => Face::NegY,
        },
        _ => Face::NegY,
    }
}
