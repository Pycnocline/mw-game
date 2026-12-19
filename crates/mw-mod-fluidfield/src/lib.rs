//! 地下流体田与抽取设备。同一份井口状态既可挂在底座上，也可用作工厂的来源闸门。
//!
//! 保留显式田格 `field_add fx fz 流体名 储量 产率` 和 `draw fx fz`，二者与设备按田格互斥。
//! 命令 `draw x y z 流体名 毫升数` 按设备所在柱查田，回执为小端 u32 毫升。
//! 设备先收取一个周期的产量，未取走的部分留在该设备中，同田的设备共享剩余储量。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod registered;
mod shard;
mod site;
mod system;
mod system_view;
pub use shard::{field_region, merge_ledgers, partition_ledger, FieldShard};
pub use site::WellSite;

use mw_fluidfield::{Field, FieldMap, Ledger};
use mw_machine::{FluidId, SourceGate};
use mw_runtime::profile::WorldProfile;
use mw_runtime::{BuildError, Builder, Module, RegionGrid};
use mw_world::BlockPos;
use mw_worldgen::LatticeFields;
use std::collections::BTreeMap;

pub use mw_fluidfield::{FieldId, CYCLE_MS, DOMAIN, FLOOR_PERCENT, RECOVER_MS};
pub use registered::{FieldDiag, FluidDrawn, FluidFieldSnapshot};
pub use system::{FieldRecovered, PumpReading};
pub use FluidFieldModule as FluidfieldModule;
pub use FluidFieldSnapshot as FieldSnapshot;
pub use Wells as FluidFieldSystem;

/// 井口命令、快照与存档域的共同名称。
pub const FLUIDFIELD_ID: &str = "base:fluidfield";

/// 由底座种子定位流体田。
#[derive(Clone, Copy, Debug, Default)]
pub struct FluidFieldModule;

impl FluidFieldModule {
    /// 按世界配置装配流体田模块；仅在测试档（`profile.sim.sharded()`）开启 `Shard` 并行。
    pub fn for_profile(profile: &WorldProfile) -> ConfiguredFluidField {
        ConfiguredFluidField {
            shard_shift: profile.sim.sharded().then_some(RegionGrid::DEFAULT_SHIFT),
        }
    }
}

/// 按世界配置构建的流体田模块。
#[derive(Clone, Copy, Debug)]
pub struct ConfiguredFluidField {
    shard_shift: Option<u32>,
}

impl ConfiguredFluidField {
    /// 当前模块是否启用了区域分片并行。
    pub fn is_sharded(&self) -> bool {
        self.shard_shift.is_some()
    }
}

fn attach_module(b: &mut Builder, sys: Wells) -> Result<(), BuildError> {
    let reg = b.registry();
    for (kind, ids) in [
        (
            "fluid",
            &["base:water", "base:crude_oil", "base:light_gas"][..],
        ),
        (
            "block",
            &["base:pump_rig_t1", "base:pump_rig_t2", "base:pump_rig_t3"],
        ),
        ("item", &["base:field_gauge"]),
    ] {
        reg.kind(kind);
        reg.ids(kind, ids.iter().map(|id| (*id).to_owned()))?;
    }
    b.system(sys)
}

impl Module for FluidFieldModule {
    fn id(&self) -> &'static str {
        FLUIDFIELD_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        attach_module(b, Wells::new(b.seed() as i64, BTreeMap::new()))
    }
}

impl Module for ConfiguredFluidField {
    fn id(&self) -> &'static str {
        FLUIDFIELD_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut sys = Wells::new(b.seed() as i64, BTreeMap::new());
        if let Some(shift) = self.shard_shift {
            sys = sys.with_sharding(shift);
        }
        attach_module(b, sys)
    }
}

/// 生成基准用抽取命令，选择该种子下有流体的列。
pub fn sample_draw(seed: u64) -> Vec<u8> {
    let map = LatticeFields::new(seed as i64);
    for x in (-3000..3000).step_by(48) {
        if let Some(f) = map.field_at(x, 0) {
            return format!("draw {x} 40 0 {} 100", f.fluid).into_bytes();
        }
    }
    Vec::new()
}

struct Tap {
    owed: u32,
    ready_at: u64,
}

/// 工厂来源闸门与底座系统共用的状态，位置是抽取设备的唯一标识。
pub struct Wells {
    map: LatticeFields,
    ledger: Ledger,
    names: BTreeMap<FluidId, String>,
    taps: BTreeMap<BlockPos, Tap>,
    now: u64,
    fields: BTreeMap<FieldId, Field>,
    total_drawn_ml: u64,
    queued: Vec<FluidDrawn>,
    shard_shift: Option<u32>,
}

impl Default for Wells {
    fn default() -> Self {
        Self::new(0, BTreeMap::new())
    }
}

impl Wells {
    /// 构造不含显式流体田的空账本。
    pub fn empty() -> Self {
        Self::default()
    }

    /// 名称表用于把工厂配方中的本地流体编号换成种子生成器使用的名称。
    pub fn new(seed: i64, names: BTreeMap<FluidId, String>) -> Self {
        Self {
            map: LatticeFields::new(seed),
            ledger: Ledger::new(),
            names,
            taps: BTreeMap::new(),
            now: 0,
            fields: BTreeMap::new(),
            total_drawn_ml: 0,
            queued: Vec::new(),
            shard_shift: None,
        }
    }

    /// 启用按 `shift` 划分的区域分片并行恢复。
    pub fn with_sharding(mut self, shift: u32) -> Self {
        self.shard_shift = Some(shift.min(8));
        self
    }

    /// 当前系统是否启用了区域分片并行恢复。
    pub fn is_sharded(&self) -> bool {
        self.shard_shift.is_some()
    }

    /// 按游戏毫秒推进储量恢复。
    pub fn advance(&mut self, dt_ms: u64) {
        let dt_ms = dt_ms.min(u64::MAX - self.now);
        self.now += dt_ms;
        // 停抽 100 个恢复间隔即满储量，之后不会再增加。避免极长空档反复执行空恢复。
        self.ledger.advance(dt_ms.min(100 * RECOVER_MS));
    }

    /// 柱下的田，未发现田时返回空值。
    pub fn field_at(&self, pos: BlockPos) -> Option<Field> {
        self.map.field_at(i64::from(pos.x), i64::from(pos.z))
    }

    fn extract(&mut self, pos: BlockPos, field: &Field, wanted: u32) -> u32 {
        if wanted == 0 {
            return 0;
        }
        let tap = self.taps.entry(pos).or_insert(Tap {
            owed: 0,
            ready_at: 0,
        });
        if tap.owed == 0 && self.now >= tap.ready_at {
            let Some(ready_at) = self.now.checked_add(CYCLE_MS) else {
                return 0;
            };
            tap.owed = self.ledger.draw(field);
            tap.ready_at = ready_at;
        }
        let give = wanted.min(tap.owed);
        tap.owed -= give;
        give
    }
}

impl SourceGate for Wells {
    fn draw(&mut self, pos: BlockPos, fluid: FluidId, wanted: u32) -> u32 {
        let Some(field) = self.field_at(pos) else {
            return 0;
        };
        if self.fields.contains_key(&field.id) || self.names.get(&fluid) != Some(&field.fluid) {
            return 0;
        }
        let amount = self.extract(pos, &field, wanted);
        self.total_drawn_ml = self.total_drawn_ml.saturating_add(u64::from(amount));
        amount
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "fluidfield",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["fluidfield"],
    domains: &[FLUIDFIELD_ID],
};
