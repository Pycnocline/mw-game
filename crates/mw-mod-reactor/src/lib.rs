//! 游戏中的五行五列棋盘、富集燃料设备和环形机组。place x y z 后跟 fission、
//! enriched 档位 增效开关，或 fusion 档位。设备内部余量由规则库保存。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod codec;
mod control;
use mw_reactor::{enriched as e, fission as f, fusion as u};
use mw_runtime::{
    sites::{next_second, Site, SiteViews, Sites},
    BuildError, Builder, Module,
};
use std::num::NonZeroU64;

/// 系统与存档域。
pub const REACTOR_ID: &str = "base:reactor";
/// 登记三种游戏发电设备及其命令入口。
pub struct ReactorModule;
impl Module for ReactorModule {
    fn id(&self) -> &'static str {
        REACTOR_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let r = b.registry();
        r.kind("block");
        r.ids(
            "block",
            [
                "base:fission_core_controller_t3",
                "base:enriched_reactor_controller_t4",
                "base:fusion_ring_controller_t5",
                "base:plasma_turbine_controller_t5",
            ]
            .map(str::to_owned),
        )?;
        r.kind("item");
        r.ids(
            "item",
            [
                "base:fission_fuel_rod",
                "base:fission_rod_spent",
                "base:fission_heat_sink",
                "base:fission_moderator",
            ]
            .map(str::to_owned),
        )?;
        b.system(Sites::<Device>::new(b.seed()))
    }
}

/// 按世界位置查询的只读诊断。
pub type ReactorSnapshot = SiteViews<Reading>;

/// 机组总产能与各类设备的局部状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// 累计输出，毫单位。
    pub energy_mu: u64,
    /// 设备独有的控制状态。
    pub status: Status,
}

/// 当前设备的消耗与运行状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// 棋盘工作档、壳体热量及当前各格剩余寿命。
    Board(f::Mode, i64, [[u64; 5]; 5]),
    /// 供料箱和最后一次限制原因。
    Enriched(e::Tanks, e::Limit),
    /// 环状态、缓冲能量、两种供料余量、环已产出的累计体积。
    Ring(u::RingState, u64, [u64; 2], u64),
}

#[derive(Clone)]
struct Device {
    unit: Unit,
    energy: u64,
}

#[derive(Clone)]
enum Unit {
    Board(Box<f::Core>),
    Enriched {
        reactor: e::Reactor,
        load: u64,
        rate: u64,
        limit: e::Limit,
    },
    Ring {
        ring: u::Ring,
        turbine: u::Turbine,
        supply: u64,
        feed: [u64; 2],
        plasma: u64,
        produced: u64,
    },
}

impl Site for Device {
    const ID: &'static str = REACTOR_ID;
    type View = Reading;
    fn place(args: &[&str]) -> Result<Self, String> {
        Ok(Self {
            unit: Unit::create(args)?,
            energy: 0,
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        self.unit.edit(op, args)?;
        Ok(Vec::new())
    }
    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        match &self.unit {
            Unit::Board(c) => {
                let dt = c.next_event_ms();
                if dt.is_none() && (c.shell_x24() == 0 || c.current_rates().shell_heat_x24 >= 0) {
                    return None;
                }
                NonZeroU64::new((1000 - now % 1000).min(dt.unwrap_or(1000)))
            }
            Unit::Enriched { load: 0, .. } => None,
            Unit::Ring {
                ring,
                supply: 0,
                turbine,
                plasma: 0,
                ..
            } if ring.state() != u::RingState::Running && turbine.credit_mu() == 0 => None,
            _ => next_second(now),
        }
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let dt = to - from;
        let output = match &mut self.unit {
            Unit::Board(c) => c.advance(dt).energy_mu,
            Unit::Enriched {
                reactor,
                load,
                rate,
                limit,
            } => {
                let o = reactor.advance(dt, *load, *rate);
                let changed = *limit != o.limit;
                *limit = o.limit;
                if o.energy_mu == 0 {
                    return changed;
                }
                o.energy_mu
            }
            Unit::Ring {
                ring,
                turbine,
                supply,
                feed,
                plasma,
                produced,
            } => {
                let step = ring.advance(dt, *supply, feed[0], feed[1]);
                feed[0] -= step.feed_a_used_ml;
                feed[1] -= step.feed_b_used_ml;
                *produced = produced.saturating_add(step.plasma_ml_out);
                *plasma = plasma.saturating_add(step.plasma_ml_out);
                let (power, used) = turbine.advance(dt, *plasma);
                *plasma -= used;
                power
            }
        };
        self.energy = self.energy.saturating_add(output);
        true
    }
    fn view(&self) -> Reading {
        let status = match &self.unit {
            Unit::Board(c) => Status::Board(
                c.mode(),
                c.shell_mheat(),
                std::array::from_fn(|r| {
                    std::array::from_fn(|col| c.life_half_ms(r, col).unwrap_or(0))
                }),
            ),
            Unit::Enriched { reactor, limit, .. } => {
                Status::Enriched(reactor.tanks().clone(), *limit)
            }
            Unit::Ring {
                ring,
                feed,
                produced,
                ..
            } => Status::Ring(ring.state(), ring.buffer_mu(), *feed, *produced),
        };
        Reading {
            energy_mu: self.energy,
            status,
        }
    }
    fn encode(&self) -> Vec<u8> {
        self.save()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::load(bytes)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "reactor",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["reactor"],
    domains: &[REACTOR_ID],
};
