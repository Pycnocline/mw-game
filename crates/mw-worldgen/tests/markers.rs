//! 流体田的地表标记：只出现在气体田和水田上，原油田没有标记，区块独立可复现。
mod common;
use common::make;
use mw_fluidfield::FieldMap;
use mw_world::{coord, BlockPos, ChunkPos, ChunkSource};
use mw_worldgen::LatticeFields;

/// 在 [-r, r) 个区块范围内找出所有标记的位置，按种类分开。
fn scan(seed: i64, r: i32) -> (Vec<BlockPos>, Vec<BlockPos>) {
    let g = make(seed);
    let (vent, spring) = (g.palette.markers.gas_vent, g.palette.markers.spring);
    let (mut vents, mut springs) = (vec![], vec![]);
    for cy in 2..8 {
        for cz in -r..r {
            for cx in -r..r {
                let pos = ChunkPos::new(coord(cx), cy, coord(cz));
                let c = g.generate(pos);
                let o = pos.origin();
                for (i, b) in c.iter() {
                    let at = BlockPos::new(
                        o.x + coord(i32::from(i.x)),
                        o.y + coord(i32::from(i.y)),
                        o.z + coord(i32::from(i.z)),
                    );
                    if b == vent {
                        vents.push(at);
                    } else if b == spring {
                        springs.push(at);
                    }
                }
            }
        }
    }
    (vents, springs)
}

#[test]
fn markers_sit_on_matching_fields_only() {
    let seed = 5;
    let (vents, springs) = scan(seed, 20);
    let map = LatticeFields::new(seed);
    let fluid = |p: &BlockPos| {
        map.field_at(i64::from(p.x), i64::from(p.z))
            .map(|f| f.fluid)
    };
    assert!(vents
        .iter()
        .all(|p| fluid(p).as_deref() == Some("light_gas")));
    assert!(springs.iter().all(|p| fluid(p).as_deref() == Some("water")));
    assert!(
        vents.len() + springs.len() > 3,
        "标记太少：{} {}",
        vents.len(),
        springs.len()
    );
}

#[test]
fn markers_are_reproducible() {
    assert_eq!(scan(9, 6), scan(9, 6));
}
