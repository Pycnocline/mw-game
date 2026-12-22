//! 地形域的视图与写入口：窗口快照读，世界写。

use crate::survival::Bindings;
use mw_items::ItemRegistry;
use mw_mod_terrain::{
    break_spec_from, chunk_of, BreakSpec, TerrainRead, TerrainState, TerrainWrite,
};
use mw_world::state::Aabb;
use mw_world::{
    placed_variant, BlockAccess, BlockId, BlockPos, BlockRegistry, Body, Registry, StateInfo,
    World, AIR,
};
use std::collections::HashMap;
use std::sync::Arc;

/// 全部方块的破坏规格与名称表，随方块表一次建好，之后只读。
#[derive(Default)]
pub(crate) struct SpecTable {
    specs: Vec<Option<BreakSpec>>,
    names: HashMap<String, BlockId>,
    /// 各方块在状态族里的位置，放置时按环境选变体用。
    states: Vec<Option<StateInfo>>,
    /// 含水方块对应的水方块。
    submerged: Vec<Option<BlockId>>,
    /// 占好几格的整机里的角色。
    bodies: Vec<Option<Body>>,
}

impl SpecTable {
    /// 掉落取自 [`Bindings::drop_of`]，状态族变体与石头掉圆石都已包含在内。
    pub(crate) fn build(reg: &Registry, items: &ItemRegistry, bindings: &Bindings) -> Self {
        let mut specs = Vec::with_capacity(reg.len());
        let mut names = HashMap::new();
        let mut states = Vec::with_capacity(reg.len());
        let mut submerged = Vec::with_capacity(reg.len());
        let mut bodies = Vec::with_capacity(reg.len());
        for raw in 0..reg.len() as u32 {
            let id = BlockId(raw);
            let drop = |_: &str| bindings.drop_of(id).map(|i| items.get(i).key.clone());
            specs.push(break_spec_from(reg, id, drop));
            states.push(reg.state(id));
            submerged.push(reg.submerged_in(id));
            bodies.push(reg.body(id).cloned());
            if let Some(def) = reg.def(id) {
                names.insert(def.name.clone(), id);
            }
        }
        Self {
            specs,
            names,
            states,
            submerged,
            bodies,
        }
    }
}

/// 本次请求的瞄准：单机的视线与触达由玩家自己的射线（`mw-player`）判定过，
/// 宿主只把“被瞄准的那一格”交给核对层。
///
/// 原因：`mw_actions` 的视线检查沿“眼位到目标中心”打射线，平地上两米外的合法命中
/// 会先穿过同层的邻格而被拒。所以单机的窗口只让瞄准格（挖）或瞄准格背后的承托格（放）
/// 参与视线，占用判定（目标格与门的上半格）仍取真实的方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Aim {
    /// 不需要视线，实心取真实方块。
    Free,
    /// 挖掘：只有目标格实心。
    Block([i32; 3]),
    /// 放置：`at` 是要放的格，`backstop` 是射线穿过它之后进入的格，视为被点击的实心方块。
    Place { at: [i32; 3], backstop: [i32; 3] },
}

/// 面编号（0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z）指向的相邻格。
pub(crate) fn face_offset(pos: [i32; 3], face: u8) -> Option<[i32; 3]> {
    let (axis, step) = match face {
        0 => (0, 1),
        1 => (0, -1),
        2 => (1, 1),
        3 => (1, -1),
        4 => (2, 1),
        5 => (2, -1),
        _ => return None,
    };
    let mut out = pos;
    out[axis] += step;
    Some(out)
}

impl Aim {
    /// 放置的瞄准：从 `eye` 朝 `at` 中心打射线，取射线离开 `at` 后进入的格。
    pub(crate) fn place(eye: [f32; 3], at: [i32; 3]) -> Self {
        let center = at.map(|c| c as f32 + 0.5);
        let dir = [0, 1, 2].map(|k| center[k] - eye[k]);
        let len = dir.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let mut backstop = at;
        let mut t = 0.0;
        while backstop == at && t < 2.0 {
            t += 0.02;
            backstop = [0, 1, 2].map(|k| (center[k] + dir[k] / len * t).floor() as i32);
        }
        Self::Place { at, backstop }
    }
}

/// 以某格为中心的立方窗口：窗口内已加载的格、是否参与视线，以及所在区块的修订。
///
/// 快照是自有数据，所以满足域视图要求的 `'static`；半径取触达距离加余量，
/// 够核对触达、视线与放置的相邻格。
pub(crate) struct TerrainSnap {
    specs: Arc<SpecTable>,
    /// 每格：方块、是否参与视线、能否被放置直接替换。
    cells: HashMap<[i32; 3], (BlockId, bool, bool)>,
    /// 非整格方块（线缆、门、半砖、花草之类）挡视线的盒子。
    partial: HashMap<[i32; 3], Vec<Aabb>>,
    revs: HashMap<[i32; 3], u64>,
    aim: Aim,
}

/// 窗口半径，格。触达 5 米加视线余量，再加整机伸出去的几格。
const RADIUS: i32 = 9;

impl TerrainSnap {
    /// 不含任何格的空窗口，供不碰地形的请求使用。
    pub(crate) fn empty(specs: Arc<SpecTable>) -> Self {
        Self {
            specs,
            cells: HashMap::new(),
            partial: HashMap::new(),
            revs: HashMap::new(),
            aim: Aim::Free,
        }
    }

    /// 单机容器只读目标方块，视线沿用玩家射线选中的格子。无放置或区块写入。
    pub(crate) fn container(world: &World, specs: Arc<SpecTable>, pos: [i32; 3]) -> Self {
        let mut snap = Self::empty(specs);
        snap.aim = Aim::Block(pos);
        if let Some(id) = world.block(BlockPos::new(pos[0], pos[1], pos[2])) {
            snap.cells.insert(pos, (id, true, false));
        }
        snap
    }

    /// 载具上的容器：只有它自己这一格，坐标是载具的格子。
    pub(crate) fn aboard(specs: Arc<SpecTable>, cell: [i32; 3]) -> Self {
        let mut snap = Self::empty(specs);
        snap.aim = Aim::Block(cell);
        snap.cells.insert(cell, (AIR, true, false));
        snap
    }

    /// 截取 `center` 周围的窗口。准星能选中的植物与火把也算参与视线，
    /// 否则挖它们时射线会穿过去。
    pub(crate) fn capture(
        world: &World,
        reg: &Registry,
        specs: Arc<SpecTable>,
        state: &TerrainState,
        center: [i32; 3],
        aim: Aim,
    ) -> Self {
        let mut snap = Self::empty(specs);
        snap.aim = aim;
        for dx in -RADIUS..=RADIUS {
            for dy in -RADIUS..=RADIUS {
                for dz in -RADIUS..=RADIUS {
                    let pos = [center[0] + dx, center[1] + dy, center[2] + dz];
                    let Some(id) = world.block(BlockPos::new(pos[0], pos[1], pos[2])) else {
                        continue;
                    };
                    let solid = reg.def(id).is_some_and(|d| {
                        d.solid || (d.visible && (!d.liquid || reg.submerged_in(id).is_some()))
                    });
                    let replaceable =
                        id != AIR && reg.def(id).is_some_and(|d| !d.solid && !d.liquid);
                    snap.cells.insert(pos, (id, solid, replaceable));
                    let boxes = mw_world::sight_boxes(reg, id);
                    if boxes != [Aabb::FULL] {
                        snap.partial.insert(pos, boxes);
                    }
                    let chunk = chunk_of(pos);
                    snap.revs.entry(chunk).or_insert_with(|| state.rev(chunk));
                }
            }
        }
        snap
    }
}

impl TerrainRead for TerrainSnap {
    fn block(&self, pos: [i32; 3]) -> Option<BlockId> {
        self.cells.get(&pos).map(|c| c.0)
    }

    fn chunk_rev(&self, chunk: [i32; 3]) -> Option<u64> {
        self.revs.get(&chunk).copied()
    }

    fn replaceable(&self, pos: [i32; 3]) -> bool {
        self.cells.get(&pos).is_some_and(|c| c.2)
    }

    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.specs.specs.get(block.0 as usize)?.clone()
    }

    fn solid(&self, pos: [i32; 3]) -> bool {
        let real = || self.cells.get(&pos).is_some_and(|c| c.1);
        match self.aim {
            Aim::Free => real(),
            Aim::Block(target) => pos == target,
            Aim::Place { at, backstop } => {
                let above = [at[0], at[1] + 1, at[2]];
                pos == backstop || ((pos == at || pos == above) && real())
            }
        }
    }

    fn sight_boxes(&self, pos: [i32; 3]) -> Vec<Aabb> {
        // 放置时的垫底格是虚拟的实心格，与它现在放着什么无关。
        let backstop = matches!(self.aim, Aim::Place { backstop, .. } if backstop == pos);
        if !backstop && !self.solid(pos) {
            return Vec::new();
        }
        match self.partial.get(&pos) {
            Some(b) if !backstop => b.clone(),
            _ => vec![Aabb::FULL],
        }
    }

    fn submerged_in(&self, block: BlockId) -> Option<BlockId> {
        self.specs
            .submerged
            .get(block.0 as usize)
            .copied()
            .flatten()
    }

    fn body(&self, block: BlockId) -> Option<Body> {
        self.specs.bodies.get(block.0 as usize).cloned().flatten()
    }

    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.specs.names.get(name).copied()
    }

    fn stacked(&self, pos: [i32; 3], face: u8, block: BlockId) -> Option<BlockId> {
        let state = |id: BlockId| self.specs.states.get(id.0 as usize).copied().flatten();
        let face = *mw_world::Face::ALL.get(usize::from(face))?;
        mw_world::stack_states(state(self.block(pos)?)?, face, state(block)?)
    }

    fn placed_variant(&self, block: BlockId, face: u8, look: u8) -> Option<BlockId> {
        let state = self.specs.states.get(block.0 as usize).copied().flatten();
        placed_variant(state, block, face, look)
    }
}

/// 把地形域的差量写进世界，区块修改记录与事件同玩家编辑一样。
pub(crate) struct WorldWriter<'a> {
    pub world: &'a mut World,
    pub reg: &'a Registry,
    /// 世界拒绝写入的格数。核对阶段已排除，出现即是程序错误。
    pub refused: u32,
}

impl TerrainWrite for WorldWriter<'_> {
    fn set(&mut self, pos: [i32; 3], block: BlockId) {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.world.set_block_with(at, block, self.reg);
        if self.world.block(at) != Some(block) {
            self.refused += 1;
        }
    }

    fn set_many(&mut self, chunk: [i32; 3], sets: &[([i32; 3], BlockId)]) {
        let at = |p: [i32; 3]| BlockPos::new(p[0], p[1], p[2]);
        let edits: Vec<_> = sets.iter().map(|&(p, b)| (at(p).local(), b)).collect();
        let chunk = mw_world::ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.world.edit_chunk(chunk, &edits, self.reg);
        let missed = sets
            .iter()
            .filter(|&&(p, b)| self.world.block(at(p)) != Some(b));
        self.refused += missed.count() as u32;
    }
}
