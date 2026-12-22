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
        if !ops.contains(&op) {
            return Err("该蜂箱不支持此操作".into());
        }
        // 两种箱型的个体存取同名，工业蜂场走它自己的后代列表。
        let prefix = (self.industrial && op == "bees").then_some("apiary");
        let line = prefix
            .into_iter()
            .chain(std::iter::once(op))
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        self.sys.command(self.at, line.as_bytes())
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
        HusbandrySnapshot {
            industrial: self.industrial,
            ..self.sys.snapshot()
        }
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
            sys: fresh.sys.restore(6, body)?,
            industrial: flag(head[0])?,
            seeded: flag(head[1])?,
            at: u64::from_le_bytes(head[2..10].try_into().map_err(|_| "蜂场站点时钟错误")?),
        })
    }
}

impl Stocked for HusbandrySnapshot {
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
