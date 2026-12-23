//! 按方块位置托管的蜂场站点：每个木蜂箱或工业蜂场各有一份独立的 [`HusbandrySystem`] 状态。
//! 由工厂宿主的站点宿主（`mw-factory-host::SiteHost`）按坐标登记；放置参数 `wood` 或 `industrial` 决定可用命令。
//! 木蜂箱接 `queen`、`breed`、`frame`；工业蜂场接 `apiary ...`；两者都接 `bees`（后代与个体物品存取）、`site`、`tank`、`take`、`capacity`。
//! 蜂箱的随机种子取宿主给的世界种子，第一次推进时按种子重建（此前不得已有蜂王）。
use crate::HusbandrySystem;
use crate::{HusbandryModule, HusbandrySnapshot};
use mw_husbandry::Hive;
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module, System, Wake};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const APIARY_SITES_ID: &str = "base:apiary_sites";
/// 木蜂箱方块。
pub const WOOD_BLOCK: &str = "base:apiary_wood";
/// 工业蜂场方块。
pub const INDUSTRIAL_BLOCK: &str = "base:apiary_industrial_t3";
/// 按坐标访问蜂场站点。
pub type ApiarySnapshot = SiteViews<HusbandrySnapshot>;

/// 蜂场站点模块，供站点宿主装入。
pub struct ApiarySitesModule;
impl Module for ApiarySitesModule {
    fn id(&self) -> &'static str {
        APIARY_SITES_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [WOOD_BLOCK, INDUSTRIAL_BLOCK].map(String::from))?;
        b.system(Sites::<ApiarySite>::new(b.seed()))
    }
}

/// 一座蜂箱站点。
#[derive(Clone)]
pub struct ApiarySite {
    sys: HusbandrySystem,
    industrial: bool,
    seeded: bool,
    at: u64,
}

const WOOD_OPS: [&str; 8] = [
    "queen", "breed", "bees", "frame", "site", "tank", "take", "capacity",
];
const INDUSTRIAL_OPS: [&str; 6] = ["apiary", "bees", "site", "tank", "take", "capacity"];

impl Site for ApiarySite {
    const ID: &'static str = APIARY_SITES_ID;
    type View = HusbandrySnapshot;
    fn place(args: &[&str]) -> Result<Self, String> {
        let industrial = match args {
            ["wood"] | [] => false,
            ["industrial"] => true,
            _ => return Err("放置参数应为 wood 或 industrial".into()),
        };
        Ok(Self {
            sys: HusbandryModule::system(0).map_err(|e| format!("{e:?}"))?,
            industrial,
            seeded: false,
            at: 0,
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let ops: &[&str] = if self.industrial {
            &INDUSTRIAL_OPS
        } else {
            &WOOD_OPS
        };
        // 宿主喂电与出货盘取货，两种箱型里前者只对工业蜂场有意义。
        if let ("unload", [item, n]) = (op, args) {
            let line = format!("take base:{item} {n}");
            return self.sys.command(self.at, line.as_bytes());
        }
        if let ("power", [on @ ("0" | "1")], true) = (op, args, self.industrial) {
            let need = self.sys.snapshot().apiary.need_w;
            let line = format!("apiary power {}", if *on == "1" { need } else { 0 });
            return self.sys.command(self.at, line.as_bytes());
        }
        if let ("store", [item, n]) = (op, args) {
            return self.store(item, n);
        }
        if !ops.contains(&op) {
            return Err("该蜂箱不支持此操作".into());
        }
        // 两种箱型的个体存取同名，工业蜂场走它自己的后代列表。
        let prefix = (self.industrial && op == "bees").then_some("apiary");
        let removed = match (op, args) {
            ("frame", _) => None,
            ("apiary", ["module", "remove", name]) => Some(format!("base:apiary_module_{name}")),
            _ => None,
        };
        if removed.is_some() && self.sys.free == 0 {
            return Err("仓位已满，卸下的模块没处放".into());
        }
        let line = prefix
            .into_iter()
            .chain(std::iter::once(op))
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        let out = self.sys.command(self.at, line.as_bytes())?;
        // 卸下的模块放进产物仓，经出货盘回到背包；蜂框有磨损，卸下即报废。
        if let Some(id) = removed {
            *self.sys.outputs.entry(id).or_default() += 1;
            self.sys.free -= 1;
        }
        Ok(out)
    }
    fn advance(&mut self, from: u64, to: u64, seed: u64) -> bool {
        if !self.seeded {
            self.sys.reseed(seed);
            self.seeded = true;
        }
        self.at += to - from;
        self.sys.settle_to(self.at);
        true
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.sys
            .next_due()
            .and_then(|t| NonZeroU64::new(t.saturating_sub(self.at).max(1)))
    }
    fn view(&self) -> HusbandrySnapshot {
        let mut view = HusbandrySnapshot {
            industrial: self.industrial,
            ..self.sys.snapshot()
        };
        if self.industrial {
            view.offspring = self.sys.apiary.offspring.clone();
        }
        view
    }
    fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.industrial), u8::from(self.seeded)];
        out.extend(self.at.to_le_bytes());
        out.extend(self.sys.save());
        out
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (head, body) = bytes.split_at_checked(10).ok_or("蜂场站点过短")?;
        let flag = |b: u8| match b {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("蜂场站点标志错误"),
        };
        let fresh = Self::place(&[])?;
        Ok(Self {
            sys: fresh
                .sys
                .restore(fresh.sys.version(), body)
                .or_else(|_| fresh.sys.restore(6, body))?,
            industrial: flag(head[0])?,
            seeded: flag(head[1])?,
            at: u64::from_le_bytes(head[2..10].try_into().map_err(|_| "蜂场站点时钟错误")?),
        })
    }
}

impl ApiarySite {
    /// 玩家从背包放进来的蜂框、模块或诱变剂。
    fn store(&mut self, item: &str, n: &str) -> Result<Vec<u8>, String> {
        let line = if let Some(f) = item
            .strip_prefix("hive_frame_")
            .filter(|_| !self.industrial)
        {
            format!("frame add {f}")
        } else if let Some(m) = item
            .strip_prefix("apiary_module_")
            .filter(|_| self.industrial)
        {
            format!("apiary module add {m}")
        } else if item == "mutagen" && self.industrial {
            format!("apiary mutagen {n}")
        } else {
            return Err("这座蜂箱不收这个".into());
        };
        self.sys.command(self.at, line.as_bytes())
    }
}

/// 页面放得进的蜂框与模块。
const FRAMES: [&str; 6] = ["life", "yield", "mutate", "stable", "humid", "climate"];
const MODULES: [&str; 4] = ["mutate", "stable", "pollinate", "sieve"];

impl Stocked for HusbandrySnapshot {
    fn accepts(&self, item: &str) -> u64 {
        let free_slot = |prefix: &str, names: &[&str], fitted: &[String], name: &str| {
            let id = format!("base:{prefix}{name}");
            u64::from(names.contains(&name) && !fitted.contains(&id))
        };
        if self.industrial {
            if item == "mutagen" {
                return 64;
            }
            item.strip_prefix("apiary_module_").map_or(0, |m| {
                free_slot("apiary_module_", &MODULES, &self.apiary.modules, m)
            })
        } else {
            item.strip_prefix("hive_frame_")
                .map_or(0, |f| free_slot("hive_frame_", &FRAMES, &self.frames, f))
        }
    }
    fn stock(&self) -> Vec<(String, u64)> {
        self.outputs
            .iter()
            .filter_map(|(id, n)| Some((id.strip_prefix("base:")?.into(), u64::from(*n))))
            .collect()
    }
}

/// 只有蜂王在世的工业蜂场要电。
impl Powered for HusbandrySnapshot {
    fn demand_per_s(&self) -> u64 {
        if self.industrial && self.apiary.life > 0 {
            u64::from(self.apiary.need_w)
        } else {
            0
        }
    }
    fn powered(&self) -> bool {
        self.apiary.power >= self.apiary.need_w
    }
}

impl HusbandrySystem {
    /// 按世界种子重建两座蜂箱；已有蜂王时保持不变。
    pub(crate) fn reseed(&mut self, seed: u64) {
        if self.house.life_left() == 0 && self.apiary.hive.life_left() == 0 {
            self.house = Hive::wood(1, seed);
            self.apiary = crate::Apiary::new(seed);
        }
    }
    /// 结算到 `now`，丢弃通知。
    pub(crate) fn settle_to(&mut self, now: u64) {
        self.settle(now);
    }
    /// 下一次到期的游戏毫秒。
    pub(crate) fn next_due(&self) -> Option<u64> {
        match self.wake() {
            Wake::At(t) => Some(t),
            _ => None,
        }
    }
}
