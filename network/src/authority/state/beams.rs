//! 大型设备景象的公开实体：随所属区块下发，客户端按它画光束、池水蓝光和白汽。

use super::AuthorityState;
use crate::sync::Entity;
use mw_wire::{encode_spectacle, SPECTACLE_ENTITY_KIND};
use mw_world::spectacle::Spectacle;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeMap;

pub(super) type Beams = BTreeMap<ChunkPos, BTreeMap<u64, Entity>>;

/// 掉落编号从小往上发，最高位留给景象实体，避免撞号。
const BEAM_ID_BASE: u64 = 1 << 63;

/// 当前维度里所有景象，按所属区块分组。
pub(super) fn current(st: &AuthorityState) -> Beams {
    let seen = st.factory.as_ref().map(|f| f.spectacles());
    group(seen.unwrap_or_default())
}

fn group(mut seen: Vec<(BlockPos, Spectacle)>) -> Beams {
    seen.sort();
    let mut out = Beams::new();
    for (i, (at, s)) in seen.into_iter().enumerate() {
        let (pos, data) = encode_spectacle(&s);
        let entity = Entity {
            kind: SPECTACLE_ENTITY_KIND,
            pos,
            data,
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
        let beams = group(vec![(
            at,
            Spectacle::star_forge(BlockPos::new(1, 181, -49)),
        )]);
        let entity = beams[&at.chunk()].values().next().unwrap();
        assert_eq!(entity.pos, [1000, 181_000, -49_000]);
        assert_eq!(entity.kind, SPECTACLE_ENTITY_KIND);
    }
}
