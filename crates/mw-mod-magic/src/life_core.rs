//! 生质祭坛核心站点：从贴着的反应釜取生质，把放上来的一件东西灌注成另一件。不用电。
//!
//! 储量、速度与符文加成取自 `mw-rites::Altar`。二级核心认同层周围 8 格里的容量、速度符文块，
//! 一级没有符文位。灌注中储量用完就停在原地，补进来接着灌。配方是暂定值，待平衡。
//!
//! 站点命令：`store 物品 件数`、`fill life_essence 毫升`、`infuse 产物`、`unload 物品 件数`、
//! `world 编号 方块名…`。拆除回执 `items:物品*件数;ml=毫升`（灌到一半的材料也在里面）。

use mw_rites::{Altar, AltarTier};
use mw_runtime::sites::world_link::{Outbox, Stocked};
use mw_runtime::sites::{parse, Site};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

use crate::life_view::CoreView;

use crate::life_reactor::LIFE_KIND;

/// 站点系统与存档域标识。
pub const CORE_ID: &str = "base:life_core_site";

/// 灌注配方：产物、原料（都不带 `base:`）与所需毫升。
pub const LIFE_RECIPES: [(&str, &str, u32); 4] = [
    ("rune_blank", "stone", 500),
    ("life_altar_rune_capacity", "rune_blank", 2_000),
    ("life_altar_rune_speed", "quartz", 2_000),
    ("life_altar_core_t2", "life_altar_core_t1", 4_000),
];

const CAPACITY_RUNE: &str = "base:life_altar_rune_capacity";
const SPEED_RUNE: &str = "base:life_altar_rune_speed";
/// 二级核心重看一遍符文的间隔。
const SCAN_MS: u64 = 3_000;
/// 同层周围 8 格。
const AROUND: [[i32; 3]; 8] = [
    [-1, 0, -1],
    [0, 0, -1],
    [1, 0, -1],
    [-1, 0, 0],
    [1, 0, 0],
    [-1, 0, 1],
    [0, 0, 1],
    [1, 0, 1],
];

/// 正在灌注的一件：第几个配方、已经灌了多少微升（千分之一毫升）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub(crate) recipe: usize,
    pub(crate) milli: u64,
}

/// 一座生质祭坛核心。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifeCore {
    pub(crate) tier: u8,
    pub(crate) runes: (u8, u8),
    pub(crate) stored_milli: u64,
    pub(crate) input: Option<(String, u32)>,
    pub(crate) job: Option<Job>,
    pub(crate) out: BTreeMap<String, u32>,
    pub(crate) outbox: Outbox,
    pub(crate) wait_ms: u64,
}

impl LifeCore {
    pub(crate) fn rules(&self) -> Altar {
        let tier = if self.tier == 1 {
            AltarTier::T1
        } else {
            AltarTier::T2
        };
        let (cap, speed) = (u32::from(self.runes.0), u32::from(self.runes.1));
        Altar::new(tier, cap, speed).expect("符文数在槽位以内")
    }

    pub(crate) fn cap_milli(&self) -> u64 {
        u64::from(self.rules().cap_ml()) * 1_000
    }

    fn remaining(job: Job) -> u64 {
        u64::from(LIFE_RECIPES[job.recipe].2) * 1_000 - job.milli
    }

    fn infusing(&self) -> bool {
        self.job.is_some() && self.stored_milli > 0
    }
}

impl Site for LifeCore {
    const ID: &'static str = CORE_ID;
    type View = CoreView;

    fn place(args: &[&str]) -> Result<Self, String> {
        let tier = match args {
            ["1"] => 1,
            ["2"] => 2,
            _ => return Err("放置参数应为 档位 1 或 2".into()),
        };
        Ok(Self {
            tier,
            runes: (0, 0),
            stored_milli: 0,
            input: None,
            job: None,
            out: BTreeMap::new(),
            outbox: Outbox::default(),
            wait_ms: 0,
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if n == 0 || u64::from(n) > self.view().accepts(item) {
                    return Err("台上放不下，或没有配方用得上它".into());
                }
                let held = self.input.get_or_insert_with(|| ((*item).to_owned(), 0));
                held.1 += n;
            }
            ("fill", [kind, n]) if *kind == LIFE_KIND => {
                let add = u64::from(parse::<u32>(n)?) * 1_000;
                self.stored_milli = (self.stored_milli + add).min(self.cap_milli());
            }
            ("infuse", [product]) => {
                if self.job.is_some() {
                    return Err("核心正忙".into());
                }
                let recipe = LIFE_RECIPES
                    .iter()
                    .position(|r| r.0 == *product)
                    .ok_or("未知配方")?;
                let (held, n) = self.input.as_mut().ok_or("台上没有原料")?;
                if held != LIFE_RECIPES[recipe].1 {
                    return Err("台上的原料不对".into());
                }
                *n -= 1;
                if *n == 0 {
                    self.input = None;
                }
                self.job = Some(Job { recipe, milli: 0 });
            }
            ("unload", [item, n]) => {
                let n: u32 = parse(n)?;
                let have = self.out.get_mut(*item).ok_or("没有这种物品")?;
                *have = have.checked_sub(n).ok_or("没有这么多")?;
                if *have == 0 {
                    self.out.remove(*item);
                }
            }
            ("world", words) => {
                let (_, names) = self.outbox.take_read(words)?;
                // 有读不到的格子时保留上一次的结果。
                if self.tier > 1 && !names.iter().any(|n| n == "?") {
                    let count = |name: &str| names.iter().filter(|n| *n == name).count() as u8;
                    let cap = count(CAPACITY_RUNE);
                    self.runes = (cap, count(SPEED_RUNE).min(8 - cap));
                    self.stored_milli = self.stored_milli.min(self.cap_milli());
                }
            }
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let mut items: BTreeMap<&str, u32> =
            self.out.iter().map(|(i, n)| (i.as_str(), *n)).collect();
        if let Some((item, n)) = &self.input {
            *items.entry(item).or_default() += n;
        }
        if let Some(job) = self.job {
            *items.entry(LIFE_RECIPES[job.recipe].1).or_default() += 1;
        }
        let list: Vec<String> = items.iter().map(|(i, n)| format!("{i}*{n}")).collect();
        let ml = self.stored_milli / 1_000;
        Ok(format!("items:{};ml={ml}", list.join(",")).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        let speed = u64::from(self.rules().speed_per_s());
        // 速度是每秒毫升，也就是每毫秒微升。
        let work = self.job.filter(|_| self.infusing()).map(|j| {
            Self::remaining(j)
                .min(self.stored_milli)
                .div_ceil(speed)
                .min(1_000)
        });
        let scan = (self.tier > 1 && self.outbox.pending().is_empty())
            .then(|| self.wait_ms.clamp(1, SCAN_MS));
        work.into_iter().chain(scan).min().and_then(NonZeroU64::new)
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let dt = to - from;
        let mut changed = false;
        if self.tier > 1 {
            self.wait_ms = self.wait_ms.saturating_sub(dt);
            if self.wait_ms == 0 && self.outbox.pending().is_empty() {
                self.wait_ms = SCAN_MS;
                changed = self.outbox.read(AROUND.to_vec()).is_ok();
            }
        }
        let speed = u64::from(self.rules().speed_per_s());
        if let Some(job) = self.job.as_mut().filter(|_| self.stored_milli > 0) {
            let used = (dt * speed)
                .min(self.stored_milli)
                .min(Self::remaining(*job));
            job.milli += used;
            self.stored_milli -= used;
            changed |= used > 0;
            if Self::remaining(*job) == 0 {
                *self
                    .out
                    .entry(LIFE_RECIPES[job.recipe].0.to_owned())
                    .or_default() += 1;
                self.job = None;
            }
        }
        changed
    }

    fn view(&self) -> CoreView {
        let rules = self.rules();
        CoreView {
            tier: self.tier,
            ml: (self.stored_milli / 1_000) as u32,
            cap_ml: rules.cap_ml(),
            speed: rules.speed_per_s(),
            input: self.input.clone(),
            job: self.job.map(|j| {
                let (product, _, need) = LIFE_RECIPES[j.recipe];
                (product, (j.milli / 1_000) as u32, need)
            }),
            out: self.out.clone(),
            requests: self.outbox.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        crate::life_codec::encode(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        crate::life_codec::decode(bytes)
    }
}
