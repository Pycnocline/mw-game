//! 把快照装回一份工厂并往后推演。推进顺序与独立服务端每刻一致：
//! 世界事件与管线、刷新箱子、推进时钟、写回箱子。

use crate::capture::{cells, Domains};
use crate::change::Change;
use crate::snapshot::{Slot, Snapshot};
use mw_factory_host::{ChestSource, ChestSync, FactoryState, SiteBinding, SourceSlot};
use mw_items::{Catalog, ItemRegistry, RecipeRegistry};
use mw_mod_logistics::site::Containers;
use mw_runtime::PackPlan;
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, Registry, World, AIR, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 预演端的箱子内容。
#[derive(Default)]
pub(crate) struct Chests(pub(crate) BTreeMap<[i32; 3], Chest>);

/// 一个箱子：容量覆盖值与各格。
pub(crate) struct Chest {
    pub(crate) cap: Option<u32>,
    pub(crate) slots: Vec<Option<SourceSlot>>,
}

impl ChestSource for Chests {
    fn slots(&self, pos: [i32; 3]) -> Option<Vec<Option<SourceSlot>>> {
        self.0.get(&pos).map(|c| c.slots.clone())
    }
    fn slot_cap(&self, pos: [i32; 3]) -> Option<u32> {
        self.0.get(&pos).and_then(|c| c.cap)
    }
    fn write(
        &mut self,
        pos: [i32; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        let chest = self.0.entry(pos).or_insert_with(|| Chest {
            cap: None,
            slots: vec![None; len],
        });
        let mut overflow = Vec::new();
        for &(i, new) in changes {
            match chest.slots.get_mut(i) {
                Some(slot) => *slot = new.map(|(item, n)| SourceSlot::Plain(item, n)),
                None => overflow.extend(new),
            }
        }
        overflow
    }
}

/// 一次预演。
pub struct Rehearsal {
    pub(crate) state: FactoryState,
    pub(crate) world: World,
    pub(crate) registry: Registry,
    pub(crate) containers: Containers,
    pub(crate) chests: Chests,
    sync: ChestSync,
    /// 快照时刻。
    pub(crate) start_ms: u64,
}

/// 与宿主相同的追加顺序：沙盒、各包物品，再接各包的后置物品。
pub fn catalog(plan: &PackPlan) -> Result<(ItemRegistry, RecipeRegistry), String> {
    let fill = || -> Result<Catalog, String> {
        let mut c = Catalog::default();
        mw_sandbox::append_items(&mut c).map_err(|e| format!("{e:?}"))?;
        mw_packs::builtin()
            .append_items(plan, &mut c)
            .map_err(|e| format!("{e:?}"))?;
        Ok(c)
    };
    let known = fill()?.build().map_err(|e| format!("{e:?}"))?.0;
    let mut c = fill()?;
    mw_packs::builtin()
        .append_late_items(plan, &mut c, &known)
        .map_err(|e| format!("{e:?}"))?;
    c.build().map_err(|e| format!("{e:?}"))
}

/// 按快照的编号顺序重建方块表。
fn registry(snap: &Snapshot) -> Result<Registry, String> {
    let mut reg = Registry::new();
    for (i, b) in snap.blocks.iter().enumerate() {
        let id = BlockId(i as u32);
        if let Some(def) = reg.def(id) {
            if def.name != b.name {
                return Err("快照的方块表与本版本不符".into());
            }
            continue;
        }
        let mut def = BlockDef::solid(&b.name, 0);
        def.solid = b.solid;
        def.opaque = b.opaque;
        if reg.register(def)? != id {
            return Err("快照的方块表与本版本不符".into());
        }
    }
    Ok(reg)
}

impl Rehearsal {
    /// 装载快照。
    pub fn load(snap: &Snapshot) -> Result<Self, String> {
        let registry = registry(snap)?;
        let manifests = mw_packs::builtin().manifests();
        let ordered = snap
            .packs
            .iter()
            .map(|id| {
                manifests
                    .iter()
                    .find(|m| m.id == id)
                    .copied()
                    .ok_or_else(|| format!("本版本没有玩法包 {id}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let plan = PackPlan { ordered };
        let (items, recipes) = catalog(&plan)?;
        let mut store = Domains(snap.domains.iter().cloned().collect());
        let (mut state, _) =
            FactoryState::open_restored(&registry, items, &recipes, snap.seed, &mut store)?;
        let packs = mw_packs::pack_sites();
        let bindings: Vec<SiteBinding> = packs
            .sites
            .iter()
            .map(|s| SiteBinding {
                block: s.block,
                target: s.target,
                place_args: s.place_args,
            })
            .collect();
        state.install_sites(&packs.modules, &bindings, &registry)?;
        state.align(snap.clock_ms, &mut store)?;
        let mut chests = Chests::default();
        for c in &snap.chests {
            let slots = c
                .slots
                .iter()
                .map(|s| match s {
                    Slot::Empty => None,
                    Slot::Stack(key, n) => Some(
                        state
                            .industry
                            .items()
                            .id(key)
                            .map_or(SourceSlot::Foreign, |id| SourceSlot::Plain(id.0, *n)),
                    ),
                    Slot::Fixed => Some(SourceSlot::Foreign),
                })
                .collect();
            chests.0.insert(c.pos, Chest { cap: c.cap, slots });
        }
        let mut world = World::new();
        for c in &snap.chunks {
            world.insert_chunk(c.pos, Chunk::filled(AIR));
        }
        for c in &snap.chunks {
            let mut ids = c
                .runs
                .iter()
                .flat_map(|&(id, n)| std::iter::repeat_n(BlockId(id), n as usize));
            for local in cells() {
                let Some(id) = ids.next().filter(|&id| id != AIR) else {
                    continue;
                };
                let at = mw_world::BlockPos::new(
                    c.pos.x * CHUNK_SIZE + i32::from(local.x),
                    c.pos.y * CHUNK_SIZE + i32::from(local.y),
                    c.pos.z * CHUNK_SIZE + i32::from(local.z),
                );
                world.set_block(at, id);
            }
        }
        let containers = Containers::new(&registry, 64);
        let mut out = Self {
            state,
            world,
            registry,
            containers,
            chests,
            sync: ChestSync::default(),
            start_ms: snap.clock_ms,
        };
        // 零时长走一步，让机器和箱子按快照内容登记好。
        out.step(0)?;
        Ok(out)
    }

    /// 试一项改动；被游戏规则拒绝时状态不变。
    pub fn apply(&mut self, change: &Change) -> Result<(), String> {
        change.apply(&mut self.state)
    }

    fn step(&mut self, ms: u64) -> Result<(), String> {
        let events = self.world.drain_events();
        self.sync.clear_removed(&self.containers, &self.chests);
        self.state
            .on_events_with_chests(&self.world, &events, &events, &mut self.containers);
        self.sync.refresh(&self.containers, &self.chests);
        self.state.advance(ms)?;
        self.sync.write_back(&self.containers, &mut self.chests);
        for (pos, id) in self.state.take_block_edits(&self.world) {
            self.world.set_block(pos, id);
        }
        Ok(())
    }

    /// 往后推进 `ms` 毫秒，每步 `step_ms`。调用方可分多次调用以显示进度。
    pub fn run(&mut self, ms: u64, step_ms: u64) -> Result<(), String> {
        let step_ms = step_ms.max(1);
        let mut left = ms;
        while left > 0 {
            let dt = left.min(step_ms);
            self.step(dt)?;
            left -= dt;
        }
        Ok(())
    }
}
