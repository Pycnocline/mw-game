use mw_structure::{Blueprint, Cell, Facing, Slot};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 一座建筑的逐格清单，按层从下往上，层内按区块分组。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildPlan {
    pub(crate) cells: Vec<(BlockPos, BlockId)>,
}

impl BuildPlan {
    /// 由任意逐格清单构造；同一位置以后写的为准。
    pub fn new(cells: impl IntoIterator<Item = (BlockPos, BlockId)>) -> Self {
        let unique: BTreeMap<_, _> = cells
            .into_iter()
            .map(|(p, id)| {
                let chunk = (p.x.div_euclid(CHUNK_SIZE), p.z.div_euclid(CHUNK_SIZE));
                ((p.y, chunk, p.x, p.z), (p, id))
            })
            .collect();
        BuildPlan {
            cells: unique.into_values().collect(),
        }
    }

    /// 在设备的清单外面再加一座厂房。已有的东西不动：只占空地、草木、流体和天然地面，
    /// 要挖空的（写空气的）格子也只挖天然地面；没载入的格子只留要放方块的。
    pub fn with_hall(
        self,
        hall: impl IntoIterator<Item = (BlockPos, BlockId)>,
        now: impl Fn(BlockPos) -> Option<BlockId>,
        blocks: &dyn BlockRegistry,
        natural: impl Fn(&str) -> bool,
    ) -> Self {
        let open = |id: BlockId| {
            let def = blocks.def(id);
            id == AIR || def.is_some_and(|d| !d.usable && (!d.solid || natural(&d.name)))
        };
        let wanted = hall.into_iter().filter(|&(pos, want)| match now(pos) {
            None => want != AIR,
            Some(id) if want == AIR => {
                open(id) && blocks.def(id).is_some_and(|d| d.solid && natural(&d.name))
            }
            Some(id) => id != want && open(id),
        });
        // 设备的格子以设备的清单为准，所以排在后面。
        Self::new(wanted.chain(self.cells.iter().copied()).collect::<Vec<_>>())
    }

    /// 放置顺序下的全部格子。
    pub fn cells(&self) -> &[(BlockPos, BlockId)] {
        &self.cells
    }
}

/// 把蓝图摆到控制器位于 `origin`、朝向 `facing` 的位置。
/// `choose` 决定每格用什么方块，返回 `None` 跳过该格。
/// 控制器取蓝图的第一个控制器方块；`segments` 夹到伸缩段允许的范围。
pub fn plan(
    blueprint: &Blueprint,
    origin: BlockPos,
    facing: Facing,
    segments: u32,
    mut choose: impl FnMut(&Slot) -> Option<BlockId>,
) -> BuildPlan {
    let mut cells = Vec::new();
    cells.extend(blueprint.controllers.first().map(|&id| (origin, id)));
    let mut put = |cell: &Cell, step: [i32; 3], n: i32| {
        if let Some(id) = choose(&cell.slot) {
            let at = [0, 1, 2].map(|a| cell.at[a] + step[a] * n);
            let [x, y, z] = facing.rotate(at);
            let pos = BlockPos {
                x: origin.x + x,
                y: origin.y + y,
                z: origin.z + z,
            };
            cells.push((pos, id));
        }
    };
    blueprint.cells.iter().for_each(|c| put(c, [0; 3], 0));
    if let Some(t) = &blueprint.telescope {
        let n = segments.clamp(t.min, t.max) as i32;
        for k in 0..n {
            t.cells.iter().for_each(|c| put(c, t.step, k));
        }
        t.tail.iter().for_each(|c| put(c, t.step, n));
    }
    BuildPlan::new(cells)
}
