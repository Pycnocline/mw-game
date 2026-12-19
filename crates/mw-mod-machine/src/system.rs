//! 加工机器运行时系统：连接机器、熔炉、冷却架与供电分配及结构事件。

use crate::cmd::parse_cmd;
use crate::types::{AllocStrategy, MachineSnapshot, RecipeSpec};
use crate::{MACHINE_ID, POWER_SOURCE_ID};
use mw_machine::{CoolingRack, FurnaceHandle, FurnaceRecipe, FurnaceSpec, Plant};
use mw_power::{
    Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind,
};
use mw_power_opt::OptAllocator;
use mw_runtime::{Context, Stage, System, Wake};
use mw_structure::StructureChanged;
use mw_world::BlockPos;
use std::collections::BTreeMap;

pub(crate) struct MachineEntry {
    pub id: usize,
    pub tier: u8,
    pub slots: usize,
    pub cap: u32,
}

pub(crate) struct FurnaceEntry {
    pub id: usize,
    pub handle: FurnaceHandle,
    pub spec: FurnaceSpec,
    pub recipe: FurnaceRecipe,
}

pub(crate) struct RackEntry {
    pub rack: CoolingRack,
    pub slots: usize,
    pub cool_ms: u64,
}

/// 在底座上运行加工机器、熔炉与冷却架的核心系统。
pub struct MachineSystem {
    pub(crate) strategy: AllocStrategy,
    pub(crate) recipes: BTreeMap<u32, RecipeSpec>,
    pub(crate) plant: Plant,
    pub(crate) circuit: crate::circuit::CircuitCache,
    pub(crate) machines: BTreeMap<BlockPos, MachineEntry>,
    pub(crate) furnaces: BTreeMap<BlockPos, FurnaceEntry>,
    pub(crate) racks: BTreeMap<BlockPos, RackEntry>,
    pub(crate) now_ms: u64,
    pub(crate) physical: Option<u64>,
    pub(crate) power_supply: u64,
    pub(crate) external_power: Option<(u64, u64)>,
    pub(crate) structures_formed: usize,
    pub(crate) structures_tracked: usize,
}

pub(crate) fn build_plant(strategy: AllocStrategy, power_watts: u64, now_ms: u64) -> Plant {
    let links = (1u8..=7)
        .map(|high_tier| Link {
            a: usize::from(high_tier),
            b: usize::from(high_tier - 1),
            kind: LinkKind::Transformer { high_tier },
            capacity: 1_000_000_000,
        })
        .collect();
    let spec = GridSpec {
        nodes: 8,
        links,
        sources: vec![Source {
            port: Port {
                node: 7,
                tier: 7,
                width: 255,
                seq: 1,
            },
            kind: SourceKind::Free,
            priority: 1,
            max_output: 1_000_000_000,
        }],
        ..Default::default()
    };
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, power_watts);
    let alloc: Box<dyn Allocator> = match strategy {
        AllocStrategy::Flow => Box::new(FlowAllocator),
        AllocStrategy::Opt => Box::new(OptAllocator::default()),
    };
    let mut plant = Plant::new(grid, alloc);
    if now_ms > 0 {
        let _ = plant.advance_to(now_ms);
    }
    plant
}

impl MachineSystem {
    /// 构造指定分配策略且不带预置配方的空加工系统，便于独立测试存档恢复校验。
    pub fn empty(strategy: AllocStrategy) -> Self {
        Self::new(strategy, BTreeMap::new())
    }

    pub(crate) fn new(strategy: AllocStrategy, recipes: BTreeMap<u32, RecipeSpec>) -> Self {
        Self {
            strategy,
            recipes,
            plant: build_plant(strategy, 0, 0),
            circuit: Default::default(),
            machines: BTreeMap::new(),
            furnaces: BTreeMap::new(),
            racks: BTreeMap::new(),
            now_ms: 0,
            power_supply: 0,
            physical: None,
            external_power: None,
            structures_formed: 0,
            structures_tracked: 0,
        }
    }
}

impl System for MachineSystem {
    type Snapshot = MachineSnapshot;

    fn name(&self) -> &'static str {
        MACHINE_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn reads(&self) -> &[&'static str] {
        &[POWER_SOURCE_ID]
    }

    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        // 快照含 now_ms：时间推进必然产生变化，无需构造两份全厂快照比较。
        // 只有同一毫秒重复运行时，才退回逐字段比较。实体接线每次都标记变化。
        let before =
            (self.physical.is_none() && self.now_ms == ctx.now_ms()).then(|| self.snapshot());
        for (_, ev) in ctx.events::<StructureChanged>() {
            self.structures_formed = ev.formed;
            self.structures_tracked = ev.tracked;
        }
        if let Some(last) = self.physical {
            if last != ctx.now_ms() {
                self.disconnected(ctx.now_ms());
            }
        } else if let Some((_, snap)) = ctx.read::<mw_power::PowerSnapshot>(POWER_SOURCE_ID) {
            self.external_power = Some((snap.available, snap.granted));
            self.plant.grid_mut().set_free_output(0, snap.granted);
        } else if self.external_power.is_some() {
            // 暂停外部电网后，之前的供电快照不能继续兑现。手动 power 命令
            // 会明确切回独立供电，保留未接入过电网的单模块行为。
            self.external_power = Some((0, 0));
            self.plant.grid_mut().set_free_output(0, 0);
        }
        if self.physical.is_none() {
            let _ = self.plant.advance_to(ctx.now_ms());
            for entry in self.racks.values_mut() {
                entry.rack.step(ctx.now_ms());
            }
        }
        self.now_ms = ctx.now_ms();
        if before.is_none_or(|before| self.snapshot() != before) {
            ctx.changed();
        }
        Wake::EveryTick
    }

    fn preflight_command(&self, _: u64, _: u64, payload: &[u8]) -> Result<(), String> {
        parse_cmd(payload).map(drop)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let cmd = parse_cmd(payload)?;
        self.apply_cmd(now_ms, cmd)
    }

    fn snapshot(&self) -> MachineSnapshot {
        self.build_snapshot()
    }

    fn refresh_snapshot(&mut self, previous: &mut MachineSnapshot) {
        self.fill_snapshot(previous);
    }

    fn save(&self) -> Vec<u8> {
        self.encode_state()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的加工系统版本 {version}"));
        }
        self.decode_state(bytes)
    }

    fn steady_span(&self, ctx: &mw_runtime::SteadyContext<'_>) -> Option<mw_runtime::SteadySpan> {
        self.production_span(ctx)
    }

    fn steady_after(&self, ctx: &mw_runtime::SteadyContext<'_>, ms: u64) -> Option<Self> {
        self.production_after(ctx, ms)
    }
}
