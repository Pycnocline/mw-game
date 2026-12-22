//! 能量光束的公开实体：随控制器所在区块下发，客户端按它画光球和光束。

use super::AuthorityState;
use crate::sync::Entity;
use mw_wire::BEAM_ENTITY_KIND;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeMap;

pub(super) type Beams = BTreeMap<ChunkPos, BTreeMap<u64, Entity>>;

/// 掉落编号从小往上发，最高位留给光束实体，避免撞号。
const BEAM_ID_BASE: u64 = 1 << 63;

/// 当前维度里所有点着的光束，按控制器所在区块分组。
pub(super) fn current(st: &AuthorityState) -> Beams {
    let lit = st.factory.as_ref().map(|f| f.lit_beams());
    group(lit.unwrap_or_default())
}

fn group(mut lit: Vec<(BlockPos, BlockPos)>) -> Beams {
    lit.sort_by_key(|(at, _)| (at.x, at.y, at.z));
    let mut out = Beams::new();
    for (i, (at, core)) in lit.into_iter().enumerate() {
        let entity = Entity {
            kind: BEAM_ENTITY_KIND,
            pos: [core.x, core.y, core.z].map(|n| n.saturating_mul(1000)),
            data: Vec::new(),
        };
        out.entry(at.chunk())
            .or_default()
            .insert(BEAM_ID_BASE + i as u64, entity);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beams_are_grouped_under_the_controller_chunk() {
        let at = BlockPos::new(1, 70, 1);
        let beams = group(vec![(at, BlockPos::new(1, 181, -49))]);
        let entity = beams[&at.chunk()].values().next().unwrap();
        assert_eq!(entity.pos, [1000, 181_000, -49_000]);
        assert_eq!(entity.kind, BEAM_ENTITY_KIND);
    }
}
