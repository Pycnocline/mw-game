//! 哪些方块有立体造型，各个朝向怎么摆。

use mw_scene::voxel::models::Models;
use mw_world::{BlockId, BlockRegistry, Body, Registry, Shape};
use std::collections::HashMap;

/// 一种朝向的机器怎么摆。
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Kind {
    pub rig: u32,
    pub turns: u8,
    /// 占地的西、下、北角相对主格。
    pub corner: [i32; 3],
    /// 占地东西、南北各几格，已按朝向转好。
    pub span: [u32; 2],
    /// 机身正上方、正面外侧那两格，取光用。
    pub lit_from: [[i32; 3]; 2],
}

/// 有造型的方块不再画方块本身，也不挡邻面；碰撞和点选按整格算。
pub(crate) fn hide_blocks(registry: &mut Registry, models: &Models) -> Result<(), String> {
    for (name, ..) in models.rigs.blocks() {
        let Some(id) = registry.lookup(name) else {
            continue;
        };
        for id in family(registry, id) {
            registry.set_shape(id, Shape::Full)?;
            registry.update(id, |def| (def.visible, def.opaque) = (false, false))?;
        }
    }
    Ok(())
}

/// 同一台机器的各个朝向，朝北在前。
fn family(registry: &Registry, id: BlockId) -> Vec<BlockId> {
    let count = registry.state(id).map_or(1, |s| s.kind.variants());
    (0..u32::from(count)).map(|i| BlockId(id.0 + i)).collect()
}

pub(super) fn kinds_of(registry: &Registry, models: &Models) -> HashMap<BlockId, Kind> {
    let mut kinds = HashMap::new();
    for (name, rig, shape) in models.rigs.blocks() {
        let Some(first) = registry.lookup(name) else {
            continue;
        };
        for (turn, id) in (0u8..).zip(family(registry, first)) {
            let cells: &[mw_world::body::Cell] = match registry.body(id) {
                Some(Body::Home(cells)) => cells,
                _ => &[],
            };
            let least = |i: usize| cells.iter().map(|c| c.at[i]).min().unwrap_or(0).min(0);
            kinds.insert(
                id,
                Kind {
                    rig,
                    // 朝向编号顺时针数，造型的转角逆时针数。
                    turns: (4 - turn % 4) % 4,
                    corner: [least(0), 0, least(2)],
                    span: match turn % 2 {
                        0 => [shape.size[0], shape.size[2]],
                        _ => [shape.size[2], shape.size[0]],
                    },
                    lit_from: [
                        [0, shape.size[1] as i32, 0],
                        mw_world::body::turned([0, 0, -1], turn),
                    ],
                },
            );
        }
    }
    kinds
}
