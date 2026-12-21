//! 被动农区机器：养鱼塘、大型养鱼塘、鱼篓、汁嘴、苗圃、集雨桶。每块方块一座独立站点。
//! 周期、产量和容量取自 `mw_crops::bio_cls_machine_later`；周围方块经站点的世界读取请求查看。
//!
//! 命令：`feed 份`（养鱼塘，1/4 份饲料）、`water 份` 与 `load 树苗甲 树苗乙`（苗圃）、`take`（取走产物，回执是数量）。
//! 暂定：鱼塘正下方 3×3（大型 5×5）须全是水；鱼篓须挨着水；汁嘴须水平挨着枫原木；
//! 苗圃产物记作一棵混合树苗；集雨桶下雨时每 30 秒进 1/4 份水（不查头顶是否露天）；本宿主没有供电，耗能机器按常开运转。
use crate::device_kind::Kind;
use crate::device_stock::unload;
use mw_crops::bio_cls_machine_later::{
    pond_fish, rain_catcher_fill, sap_stored, trap_fish, FISH_TRAP_CAP, NURSERY_WATER_QUARTERS,
    POND_T1_FEED_QUARTERS, POND_T1_SIDE, POND_T3_FEED_QUARTERS, POND_T3_SIDE,
    RAIN_CATCHER_CAPACITY_QUARTERS, SAP_CAPACITY_QUARTERS,
};
use mw_genome::{Dec, Enc};
use mw_runtime::sites::world_link::{Outbox, RainAware, WorldRequest, WorldRequests};
use mw_runtime::sites::{parse, Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const FARM_DEVICES_ID: &str = "base:farm_devices";
/// 方块与放置参数。
pub const DEVICE_BLOCKS: [(&str, &str); 6] = [
    ("base:fish_pond_t1", "pond"),
    ("base:fish_pond_t3", "large_pond"),
    ("base:fish_trap", "trap"),
    ("base:sap_tap", "sap_tap"),
    ("base:nursery_t2", "nursery"),
    ("base:rain_catcher", "rain_catcher"),
];
/// 宿主读世界时需要认得出的方块。
pub const DEVICE_PROBES: [&str; 2] = [WATER, MAPLE];
/// 按坐标访问被动机器。
pub type FarmDeviceSnapshot = SiteViews<FarmDeviceView>;

pub(super) const WATER: &str = "base:water";
pub(super) const MAPLE: &str = "base:log_maple";
/// 每隔多久重新查看周围方块。
const PROBE_MS: u64 = 10_000;

/// 一台被动机器的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarmDeviceView {
    /// 放置参数名。
    pub kind: &'static str,
    /// 周围方块是否符合要求。
    pub placed_well: bool,
    /// 饲料或水，1/4 份。
    pub supply: u32,
    /// 待取产物：鱼数、树液 1/4 份数或树苗数。
    pub pending: u32,
    /// 本周期已走的游戏毫秒。
    pub progress_ms: u64,
    requests: Vec<WorldRequest>,
    rain_seen: Option<bool>,
}

impl WorldRequests for FarmDeviceView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl RainAware for FarmDeviceView {
    fn rain_seen(&self) -> Option<bool> {
        self.rain_seen
    }
}

/// 一台被动机器站点。
#[derive(Clone)]
pub struct FarmDevice {
    kind: Kind,
    placed_well: bool,
    supply: u32,
    pending: u32,
    progress: u64,
    probe: u64,
    raining: bool,
    saplings: Option<(String, String)>,
    out: Outbox,
}

impl FarmDevice {
    fn look(&mut self) {
        let offsets = self.kind.offsets();
        if !offsets.is_empty() && self.out.pending().is_empty() {
            // 请求箱最多挂一条，一定排得进。
            let _ = self.out.read(offsets);
        }
    }
    fn runnable(&self) -> bool {
        self.placed_well
            && match self.kind {
                Kind::Pond => self.supply >= POND_T1_FEED_QUARTERS,
                Kind::LargePond => self.supply >= POND_T3_FEED_QUARTERS,
                Kind::Trap => self.pending < FISH_TRAP_CAP,
                Kind::SapTap => self.pending < SAP_CAPACITY_QUARTERS,
                Kind::Nursery => self.saplings.is_some() && self.supply >= NURSERY_WATER_QUARTERS,
                Kind::RainCatcher => self.raining && self.pending < RAIN_CATCHER_CAPACITY_QUARTERS,
            }
    }
    fn complete(&mut self) {
        let period = self.kind.period_ms();
        match self.kind {
            Kind::Pond | Kind::LargePond => {
                let large = self.kind == Kind::LargePond;
                let side = if large { POND_T3_SIDE } else { POND_T1_SIDE };
                let (fish, rest) = pond_fish(large, side, self.supply, period);
                self.supply = rest;
                self.pending = self.pending.saturating_add(fish);
            }
            Kind::Trap => self.pending = trap_fish(self.pending, period),
            Kind::SapTap => self.pending = sap_stored(self.pending, period),
            Kind::RainCatcher => self.pending = rain_catcher_fill(self.pending, 1, self.raining),
            Kind::Nursery => {
                self.supply -= NURSERY_WATER_QUARTERS;
                self.saplings = None;
                self.pending = self.pending.saturating_add(1);
            }
        }
    }
    fn add_supply(&mut self, args: &[&str]) -> Result<(), String> {
        let [n] = args else {
            return Err("应给出份数".into());
        };
        let n: u32 = parse(n)?;
        self.supply = self.supply.checked_add(n).ok_or("份数过多")?;
        Ok(())
    }
}

impl Site for FarmDevice {
    const ID: &'static str = FARM_DEVICES_ID;
    type View = FarmDeviceView;
    fn place(args: &[&str]) -> Result<Self, String> {
        let [name] = args else {
            return Err("放置参数应为机器种类".into());
        };
        let kind = Kind::ALL
            .into_iter()
            .find(|k| k.name() == *name)
            .ok_or("未知农区机器")?;
        let mut d = Self {
            kind,
            placed_well: kind.offsets().is_empty(),
            supply: 0,
            pending: 0,
            progress: 0,
            probe: 0,
            raining: false,
            saplings: None,
            out: Outbox::default(),
        };
        d.look();
        Ok(d)
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, self.kind) {
            ("world", _) => {
                let (_, names) = self.out.take_read(args)?;
                let suits = self.kind.suits(&names);
                // 有格子还没读到时保留上一次的结论。
                if suits || !names.iter().any(|n| n == "?") {
                    self.placed_well = suits;
                }
            }
            ("feed", Kind::Pond | Kind::LargePond) | ("water", Kind::Nursery) => {
                self.add_supply(args)?;
            }
            ("load", Kind::Nursery) => {
                let [a, b] = args else {
                    return Err("应给出两种树苗".into());
                };
                if !a.starts_with("base:sapling") || !b.starts_with("base:sapling") || a == b {
                    return Err("需要两种不同的树苗".into());
                }
                if self.saplings.is_some() {
                    return Err("苗圃里已有树苗".into());
                }
                self.saplings = Some(((*a).into(), (*b).into()));
            }
            ("rain", Kind::RainCatcher) => {
                self.raining = match args {
                    ["0"] => false,
                    ["1"] => true,
                    _ => return Err("下雨状态应为 0 或 1".into()),
                };
            }
            ("unload", _) => unload(self.kind.name(), &mut self.pending, args)?,
            ("take", _) => {
                if self.pending == 0 {
                    return Err("没有可取的产物".into());
                }
                return Ok(std::mem::take(&mut self.pending).to_string().into_bytes());
            }
            _ => return Err("这台机器没有这个操作".into()),
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        let look = (!self.kind.offsets().is_empty()).then(|| PROBE_MS - self.probe);
        let work = self
            .runnable()
            .then(|| self.kind.period_ms() - self.progress);
        look.into_iter().chain(work).min().and_then(NonZeroU64::new)
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut left = to - from;
        let mut changed = false;
        if !self.kind.offsets().is_empty() {
            let waited = self.probe + left;
            if waited >= PROBE_MS {
                self.look();
                changed = true;
            }
            self.probe = waited % PROBE_MS;
        }
        while left > 0 && self.runnable() {
            let step = left.min(self.kind.period_ms() - self.progress);
            left -= step;
            self.progress += step;
            if self.progress == self.kind.period_ms() {
                self.progress = 0;
                self.complete();
                changed = true;
            }
        }
        changed
    }
    fn view(&self) -> FarmDeviceView {
        FarmDeviceView {
            kind: self.kind.name(),
            placed_well: self.placed_well,
            supply: self.supply,
            pending: self.pending,
            progress_ms: self.progress,
            requests: self.out.pending().to_vec(),
            rain_seen: (self.kind == Kind::RainCatcher).then_some(self.raining),
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.out.encode_into(&mut bytes);
        let mut e = Enc::new();
        e.u8(self.kind as u8)
            .u8(self.placed_well.into())
            .u32(self.supply)
            .u32(self.pending)
            .u64(self.progress)
            .u64(self.probe);
        let (a, b) = self.saplings.clone().unwrap_or_default();
        e.str(&a).str(&b).u8(self.raining.into());
        bytes.extend(e.finish());
        bytes
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut rest = bytes;
        let out = Outbox::decode_from(&mut rest)?;
        let mut d = Dec::new(rest);
        let kind = *Kind::ALL.get(usize::from(d.u8()?)).ok_or("未知农区机器")?;
        let placed_well = d.u8()? == 1;
        let (supply, pending) = (d.u32()?, d.u32()?);
        let (progress, probe) = (d.u64()?, d.u64()?);
        let (a, b) = (d.str()?.to_owned(), d.str()?.to_owned());
        let raining = d.u8()? == 1;
        d.finish()?;
        if progress >= kind.period_ms() || probe >= PROBE_MS {
            return Err("农区机器进度非法".into());
        }
        Ok(Self {
            kind,
            placed_well,
            supply,
            pending,
            progress,
            probe,
            raining,
            saplings: (!a.is_empty()).then_some((a, b)),
            out,
        })
    }
}

/// 被动农区机器模块，供站点宿主装入。
pub struct FarmDevicesModule;
impl Module for FarmDevicesModule {
    fn id(&self) -> &'static str {
        FARM_DEVICES_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", DEVICE_BLOCKS.map(|d| d.0.to_owned()))?;
        b.system(Sites::<FarmDevice>::new(b.seed()))
    }
}
