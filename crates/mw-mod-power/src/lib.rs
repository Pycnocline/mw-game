//! 电网试点。命令 `supply 编号 功率` 调节 20 台发电机的可用出力，
//! `demand 编号 功率` 调节 200 台负载的需求，设备编号从 0 开始。
//! 每台功率范围为 0 至 30 单位/秒。供电量为累计交付的毫单位。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod blocks;
pub mod chunk_anchor;
mod grid;
pub use blocks::{BlockPowerModule, Blocks, PowerChanged, PowerReading, BLOCK_POWER_ID};
pub use chunk_anchor::{
    AnchorChange, AnchorError, AnchorKey, AnchorState, ChunkAnchor, ChunkAnchorView, ChunkAnchors,
    CHUNK_ANCHOR_DOMAIN, CHUNK_ANCHOR_GRACE_MS, CHUNK_ANCHOR_RADIUS_H, CHUNK_ANCHOR_RADIUS_V,
    CHUNK_ANCHOR_VERSION, LOCAL_OWNER_ID,
};
pub mod site;

use grid::{grid, Consumers, LOADS, RATING, SOURCES};
use mw_power::Grid;
use mw_runtime::{BuildError, Builder, Context, Module, Reader, System, Wake, Writer};

/// 模块、系统和存档域共用的稳定标识。
pub const POWER_ID: &str = "base:power";

/// 运行时可选的电网分配策略。
#[derive(Clone, Copy, Debug)]
pub enum Strategy {
    /// 按优先顺序分配整批功率。
    Flow,
    /// 在整批分配的基础上优化线路使用。
    Opt,
}

/// 向世界登记电网和计量系统。
pub struct PowerModule(Strategy);

impl PowerModule {
    /// 指定本次启动的分配器，读档时沿用启动参数。
    pub fn new(strategy: Strategy) -> Self {
        Self(strategy)
    }
}

impl Module for PowerModule {
    fn id(&self) -> &'static str {
        POWER_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(PowerSystem::new(self.0, [0; SOURCES], [0; LOADS], 0, 0))
    }
}

/// 可传至其他线程的电网读数。
pub use mw_power::PowerSnapshot;

struct PowerSystem {
    strategy: Strategy,
    grid: Grid,
    supply: [u8; SOURCES],
    clients: Consumers,
}

impl PowerSystem {
    fn new(
        strategy: Strategy,
        supply: [u8; SOURCES],
        demand: [u8; LOADS],
        settled_ms: u64,
        delivered: u128,
    ) -> Self {
        let mut grid = grid();
        for (i, &n) in supply.iter().enumerate() {
            grid.set_free_output(i, n.into());
        }
        let mut clients = Consumers {
            demand,
            granted: 0,
            settled_ms,
            delivered,
        };
        clients.dispatch(&grid, strategy, settled_ms);
        Self {
            strategy,
            grid,
            supply,
            clients,
        }
    }
}

impl System for PowerSystem {
    type Snapshot = PowerSnapshot;

    fn name(&self) -> &'static str {
        POWER_ID
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if self.clients.granted == 0 {
            return Wake::Idle;
        }
        self.clients.settle(ctx.now_ms());
        ctx.changed();
        Wake::EveryTick
    }

    fn steady_span(&self, ctx: &mw_runtime::SteadyContext<'_>) -> Option<mw_runtime::SteadySpan> {
        // 固定电网只有外部命令会改变分配。无负载时下一步会休眠，交还正常调度。
        (self.clients.granted != 0 && self.clients.settled_ms == ctx.now_ms()).then_some(
            mw_runtime::SteadySpan {
                period_ms: ctx.tick_ms(),
                max_cycles: (u64::MAX - ctx.now_ms()) / ctx.tick_ms(),
            },
        )
    }

    fn steady_after(&self, ctx: &mw_runtime::SteadyContext<'_>, ms: u64) -> Option<Self> {
        let mut next = Self::new(
            self.strategy,
            self.supply,
            self.clients.demand,
            self.clients.settled_ms,
            self.clients.delivered,
        );
        next.clients.settle(ctx.now_ms().checked_add(ms)?);
        Some(next)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "电网命令须为 UTF-8")?;
        let mut parts = text.split_ascii_whitespace();
        let action = parts.next();
        let id: usize = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or("缺少设备编号")?;
        let power: u8 = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or("缺少功率")?;
        if power > RATING || parts.next().is_some() {
            return Err("设备功率应在 0 到 30 之间，且不能有额外参数".into());
        }
        match action {
            Some("supply") if id < SOURCES => {
                self.supply[id] = power;
                self.grid.set_free_output(id, power.into());
            }
            Some("demand") if id < LOADS => self.clients.demand[id] = power,
            _ => return Err("未知电网命令或设备编号越界".into()),
        }
        self.clients.dispatch(&self.grid, self.strategy, now_ms);
        Ok(self.clients.granted.to_le_bytes().to_vec())
    }

    fn snapshot(&self) -> PowerSnapshot {
        PowerSnapshot {
            available: self.supply.iter().copied().map(u64::from).sum(),
            requested: self.clients.demand.iter().copied().map(u64::from).sum(),
            granted: self.clients.granted,
            delivered: self.clients.delivered,
        }
    }

    fn save(&self) -> Vec<u8> {
        Writer::new()
            .bytes(&self.supply)
            .bytes(&self.clients.demand)
            .u64(self.clients.settled_ms)
            .bytes(&self.clients.delivered.to_le_bytes())
            .finish()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("无法识别电网版本 {version}"));
        }
        let mut r = Reader::new(bytes);
        let supply: [u8; SOURCES] = r.bytes()?.try_into().map_err(|_| "发电机数量不符")?;
        let demand: [u8; LOADS] = r.bytes()?.try_into().map_err(|_| "负载数量不符")?;
        let now = r.u64()?;
        let total = u128::from_le_bytes(r.bytes()?.try_into().map_err(|_| "供电量长度不符")?);
        if !r.is_empty()
            || supply.iter().chain(&demand).any(|&n| n > RATING)
            || total > u128::from(now) * SOURCES as u128 * u128::from(RATING)
        {
            return Err("电网数据非法".into());
        }
        Ok(Self::new(self.strategy, supply, demand, now, total))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "power",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["power"],
    domains: &[POWER_ID, BLOCK_POWER_ID],
};
