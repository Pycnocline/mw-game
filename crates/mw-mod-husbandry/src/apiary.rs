//! 工业蜂场：一座带模块的蜂箱，与木蜂箱共用产物仓与场地。
//! 增变、稳定模块改突变概率，授粉模块只给出读数，筛粉模块抬高花粉团产出。
//! 命令：`apiary queen 甲 乙`、`apiary breed`、`apiary module add|remove 名`、`apiary power 功率`、`apiary mutagen 份数`。
//! 模块规则取自 `mw-crops`，数值均为其提议值；诱变剂暂以份数命令补给。
use crate::io::{num, Ports};
use crate::HusbandrySystem;
use mw_crops::bio_cls_module_later as rules;
use mw_crops::bio_cls_module_later::ApiaryModule;
use mw_genome::{Accum, Dec, Enc, Genome, SiteView, Space};
use mw_husbandry::{BeeRules, Hive, HiveEvent, HiveIo, Mods, Queen};

/// 花粉团物品。
pub const POLLEN: &str = "base:pollen_cluster";

/// 蜂场读数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiaryReadout {
    /// 已装模块的物品标识。
    pub modules: Vec<String>,
    /// 蜂王剩余周期。
    pub life: u32,
    /// 剩余诱变剂份数。
    pub mutagen: u32,
    /// 待取出的后代个数。
    pub offspring: usize,
    /// 授粉半径（格）与概率（万分点）。
    pub pollinate: (u32, u32),
    /// 已接入功率。
    pub power: u32,
    /// 蜂场所需功率：基础加模块追加。
    pub need_w: u32,
}

/// 工业蜂场状态。
#[derive(Clone, Debug)]
pub struct Apiary {
    pub(crate) hive: Hive,
    pub(crate) modules: Vec<ApiaryModule>,
    pub(crate) pollen: Accum,
    pub(crate) mutagen: u32,
    pub(crate) births: u64,
    pub(crate) power: u32,
    pub(crate) offspring: Vec<(bool, Genome)>,
}

const ALL: [ApiaryModule; 4] = [
    ApiaryModule::Mutate,
    ApiaryModule::Stable,
    ApiaryModule::Pollinate,
    ApiaryModule::Sieve,
];

impl Apiary {
    /// 空蜂场。
    pub fn new(seed: u64) -> Self {
        Self {
            hive: Hive::industrial(2, seed, Mods::default()).expect("默认模块合法"),
            modules: vec![],
            pollen: Accum::default(),
            mutagen: 0,
            births: 0,
            power: 0,
            offspring: vec![],
        }
    }
    fn need_w(&self) -> u32 {
        Mods::default().power_w() + rules::apiary_extra_power_w(&self.modules)
    }
    /// 增变需要有诱变剂才生效。
    fn effective(&self) -> Vec<ApiaryModule> {
        self.modules
            .iter()
            .copied()
            .filter(|m| *m != ApiaryModule::Mutate || self.mutagen > 0)
            .collect()
    }
    fn derive(&self, base: &BeeRules) -> BeeRules {
        let on = self.effective();
        let mut r = base.clone();
        for row in &mut r.mutations.rules {
            row.chance = rules::apiary_mutation_bp(u32::from(row.chance), &on) as u16;
        }
        r
    }
    pub(crate) fn wake(&self, now: u64, cycle_ms: u32) -> Option<u64> {
        let live = self.hive.life_left() != 0 && self.power >= self.need_w();
        live.then(|| now + u64::from(cycle_ms - self.hive.progress_ms()))
    }
    pub(crate) fn readout(&self) -> ApiaryReadout {
        let (radius, bp) = rules::pollination(&self.modules);
        ApiaryReadout {
            modules: self.modules.iter().map(|m| m.id().into()).collect(),
            life: self.hive.life_left(),
            mutagen: self.mutagen,
            offspring: self.offspring.len(),
            pollinate: (radius, bp),
            power: self.power,
            need_w: self.need_w(),
        }
    }
    /// 写入蜂场段（不含后代列表）。
    pub fn encode(&self, e: &mut Enc) {
        self.hive.encode(e);
        e.u8(self.modules.len() as u8);
        for m in &self.modules {
            e.u8(ALL.iter().position(|x| x == m).unwrap_or(0) as u8);
        }
        e.u32(self.pollen.rem)
            .u32(self.mutagen)
            .u64(self.births)
            .u32(self.power);
    }
    pub(crate) fn decode_tail(&mut self, d: &mut Dec<'_>, r: &BeeRules) -> Result<(), String> {
        let fb = r.fallbacks();
        let mut log = mw_genome::RewriteLog::default();
        self.hive = Hive::decode_for(d, r, &fb, &mut log)?;
        self.modules.clear();
        for _ in 0..d.u8()? {
            let m = *ALL.get(usize::from(d.u8()?)).ok_or("未知蜂场模块")?;
            rules::apiary_install(&self.modules, m).map_err(|_| "蜂场模块冲突")?;
            self.modules.push(m);
        }
        self.pollen = Accum { rem: d.u32()? };
        self.mutagen = d.u32()?;
        self.births = d.u64()?;
        self.power = d.u32()?;
        Ok(())
    }
}

struct Io<'a> {
    ports: &'a Ports,
    power: u32,
}
impl HiveIo for Io<'_> {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn space(&self) -> &dyn Space {
        self.ports
    }
    fn site(&self) -> &dyn SiteView {
        self.ports
    }
}

impl HusbandrySystem {
    /// 结算工业蜂场到 `now`，返回已入库的产物。
    pub(crate) fn settle_apiary(&mut self, now: u64, ports: &Ports) -> Vec<(String, u32)> {
        let mut goods = vec![];
        let a = &mut self.apiary;
        let rules_now = a.derive(&self.rules.bees);
        // 追加功率先从接入功率里扣，剩下的才够不够蜂箱基础功率。
        let extra = rules::apiary_extra_power_w(&a.modules);
        let io = Io {
            ports,
            power: a.power.saturating_sub(extra),
        };
        let before = a.hive.life_left();
        let report = a.hive.advance_to(now, &rules_now, &io);
        let _ = before;
        for event in report.events {
            match event {
                HiveEvent::CycleDone { produced, .. } => {
                    goods.extend(produced);
                    let rate = if a.modules.contains(&ApiaryModule::Sieve) {
                        rules::POLLEN_MILLI_MODULE
                    } else {
                        rules::POLLEN_MILLI_BASE
                    };
                    let n = a.pollen.add(rate, 100, 1);
                    if n > 0 && ports.short_by(&[(POLLEN, n)]).is_empty() {
                        goods.push((POLLEN.into(), n));
                    }
                }
                HiveEvent::QueenDied { newborn, .. } => {
                    let born = u64::from(newborn.princess.is_some()) + newborn.drones.len() as u64;
                    if a.modules.contains(&ApiaryModule::Mutate) {
                        let due = rules::mutagen_due(a.births, a.births + born);
                        a.mutagen = a.mutagen.saturating_sub(due as u32);
                    }
                    a.births += born;
                    self.site.consume(&newborn.fluid_used);
                    a.offspring.extend(newborn.princess.map(|g| (true, g)));
                    a.offspring
                        .extend(newborn.drones.into_iter().map(|g| (false, g)));
                }
                HiveEvent::Stalled { .. } => {}
            }
        }
        goods
    }

    /// 处理 `apiary ...` 命令；不属于蜂场的命令返回 `Ok(false)`。
    pub(crate) fn apply_apiary(&mut self, args: &[&str]) -> Result<bool, String> {
        let [first, rest @ ..] = args else {
            return Ok(false);
        };
        if *first != "apiary" {
            return Ok(false);
        }
        match rest {
            ["queen", a, b] => {
                let q = Queen {
                    genome: self.parent(a)?,
                    mate: self.parent(b)?,
                };
                self.apiary.hive.insert_queen(q, &self.rules.bees)?;
            }
            ["breed"] if self.apiary.hive.life_left() == 0 => {
                let o = &mut self.apiary.offspring;
                let f = o.iter().position(|p| p.0).ok_or("没有母蜂")?;
                let genome = o.remove(f).1;
                let m = o
                    .iter()
                    .position(|p| !p.0)
                    .ok_or_else(|| "没有雄蜂".to_string());
                let mate = match m {
                    Ok(m) => o.remove(m).1,
                    Err(e) => {
                        o.insert(f, (true, genome));
                        return Err(e);
                    }
                };
                self.apiary
                    .hive
                    .insert_queen(Queen { genome, mate }, &self.rules.bees)?;
                self.free += 2;
            }
            ["module", "add", name] => {
                let m = module(name)?;
                rules::apiary_install(&self.apiary.modules, m).map_err(|e| format!("{e:?}"))?;
                self.apiary.modules.push(m);
            }
            ["module", "remove", name] => {
                let m = module(name)?;
                let at = self
                    .apiary
                    .modules
                    .iter()
                    .position(|x| *x == m)
                    .ok_or("未装该模块")?;
                self.apiary.modules.remove(at);
            }
            ["power", n] => self.apiary.power = num(n)?,
            ["mutagen", n] => {
                self.apiary.mutagen = self
                    .apiary
                    .mutagen
                    .checked_add(num(n)?)
                    .ok_or("诱变剂过多")?;
            }
            _ => return Err("未知蜂场命令".into()),
        }
        Ok(true)
    }
}

fn module(name: &str) -> Result<ApiaryModule, String> {
    ALL.into_iter()
        .find(|m| m.id().strip_prefix("base:apiary_module_") == Some(name))
        .ok_or_else(|| "未知蜂场模块".into())
}
