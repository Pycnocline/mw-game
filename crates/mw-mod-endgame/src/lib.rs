//! 终局设备接线。place x y z 后接 collector 单元数、resolver、catalyst 或 tower 层数。
//! power 设置可用功率。feed 输入样本数与工质毫升，order 给熔炉排批。
//! take 取走微粒，或取走解析产物和热工质，依次返回两个 u64。
//! 塔用 demand 设置放电需求，layer add/remove 改变容量。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod unit;
use mw_endgame::vault_tower::{Eta, Tower};
use mw_endgame_grid::{CatalystUnit, CollectorUnit, ResolverUnit};
use mw_runtime::{
    sites::{next_second, parse, Site, SiteViews, Sites},
    BuildError, Builder, Module, Reader, Writer,
};
use std::num::NonZeroU64;

/// 模块、命令目标和存档域。
pub const ENDGAME_ID: &str = "base:endgame";
/// 登记四种终局设备。
pub struct EndgameModule;
impl Module for EndgameModule {
    fn id(&self) -> &'static str {
        ENDGAME_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            [
                "base:particle_collector",
                "base:resolver_controller_t3",
                "base:catalyst_forge_controller",
                "base:vault_core",
            ]
            .map(str::to_owned),
        )?;
        reg.kind("item");
        reg.ids("item", ["base:stellar_particle".to_owned()])?;
        b.system(Sites::<Device>::new(b.seed()))
    }
}
/// 按世界坐标查询设备运行和产出。
pub type EndgameSnapshot = SiteViews<Reading>;

/// 设备上一次结算时的功率与账目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// 输入端可用功率，单位每秒。
    pub supply: u64,
    /// 所需功率，储能塔则是外部负载。
    pub demand: u64,
    /// 各设备自己的产出和库存。
    pub status: Status,
}

/// 收集器、解析炉、催化炉与分层储能塔的状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// 微粒库存、进度毫秒。
    Collector(u64, u64),
    /// 累计批数、当前产物库存、高温工质毫升、累计耗电毫单位。
    Resolver(u64, u64, u64, u64),
    /// 已完成批数、排队批数、在制批数、催化液与残液毫升。
    Catalyst(u32, u32, usize, u64, u64),
    /// 当前层数、存量毫单位、累计交付毫单位。
    Tower(u8, u64, u128),
}

#[derive(Clone)]
enum Unit {
    Collector(CollectorUnit),
    Resolver(ResolverUnit, u32, u64),
    Catalyst(CatalystUnit),
    Tower(Box<Tower>, u64, u128),
}

#[derive(Clone)]
struct Device {
    unit: Unit,
    supply: u64,
    // 电力客户在恢复时从零开始计时，绝对世界时间由站点宿主管理。
    clock: u64,
}

impl Site for Device {
    const ID: &'static str = ENDGAME_ID;
    type View = Reading;
    fn place(args: &[&str]) -> Result<Self, String> {
        let unit = Unit::create(args)?;
        Ok(Self {
            unit,
            supply: 0,
            clock: 0,
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let mut out = Writer::new();
        match (op, args, &mut self.unit) {
            ("power", [s], _) => self.supply = u64::from(parse::<u32>(s)?),
            ("take", [], Unit::Collector(c)) => {
                out.u64(c.take()).u64(0);
            }
            ("take", [], Unit::Resolver(r, ..)) => {
                out.u64(r.take_products().values().sum())
                    .u64(r.take_hot_fluid(u64::MAX));
            }
            ("feed", [samples, ml], Unit::Resolver(r, s, m)) => {
                let (n, fluid) = (parse(samples)?, parse(ml)?);
                *s = s.checked_add(n).ok_or("样本超限")?;
                *m = m.checked_add(fluid).ok_or("工质超限")?;
                r.add_samples(n);
                r.add_working_fluid(fluid);
            }
            ("order", [n], Unit::Catalyst(c)) => {
                let f = c.forge();
                let n = parse(n)?;
                f.done
                    .checked_add(f.waiting)
                    .and_then(|x| x.checked_add(f.in_flight() as u32))
                    .and_then(|x| x.checked_add(n))
                    .ok_or("批数超限")?;
                c.order(n);
            }
            ("demand", [s], Unit::Tower(_, d, _)) => *d = u64::from(parse::<u32>(s)?),
            ("layer", [action], Unit::Tower(t, ..)) => {
                match *action {
                    "add" => t.add_layer(),
                    "remove" => t.remove_layer(),
                    _ => return Err("层数操作错误".into()),
                }
                .map_err(|e| format!("储能塔无法调整层数 {e:?}"))?;
            }
            _ => return Err("终局设施操作不匹配".into()),
        }
        self.unit.grant(self.clock, self.supply);
        Ok(out.finish())
    }
    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        let need = self.unit.demand(self.clock);
        if let Unit::Tower(t, ..) = &self.unit {
            let ms = match t.eta(self.supply, need) {
                Eta::Steady if t.stored_milli() == 0 && self.supply == 0 || need == 0 => {
                    return None
                }
                Eta::Steady => 1000,
                Eta::FullIn(ms) | Eta::EmptyIn(ms) => ms,
            };
            return NonZeroU64::new(ms.min(next_second(now)?.get()));
        }
        if need > self.supply {
            return None;
        }
        // 功率不够时电力客户冻结。在制批次结束后仍可无电再生残液。
        let client = self.unit.client()?;
        let event = client
            .next_event_ms(self.clock)
            .and_then(|t| t.checked_sub(self.clock));
        let regen = matches!(&self.unit,Unit::Catalyst(c) if c.forge().residue_ml>0);
        if event.is_none() && !regen {
            return None;
        }
        NonZeroU64::new(event.unwrap_or(1000).min(next_second(now)?.get()))
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        if let Unit::Tower(t, d, total) = &mut self.unit {
            *total += u128::from(t.step(to - from, self.supply, *d).delivered_out);
        } else {
            self.clock += to - from;
            self.unit.grant(self.clock, self.supply);
        }
        true
    }
    fn view(&self) -> Reading {
        Reading {
            supply: self.supply,
            demand: self.unit.demand(self.clock),
            status: self.unit.status(),
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.supply);
        self.unit.write(&mut w);
        w.finish()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let supply = r.u64()?;
        let mut unit = Unit::read(&mut r)?;
        if !r.is_empty() || supply > u64::from(u32::MAX) {
            return Err("终局设施数据错误".into());
        }
        unit.grant(0, supply);
        Ok(Self {
            unit,
            supply,
            clock: 0,
        })
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "endgame",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["endgame"],
    domains: &[ENDGAME_ID],
};
