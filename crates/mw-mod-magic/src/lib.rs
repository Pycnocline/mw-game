//! 成分锅与仪式的宿主接口。物品成分、配方和摆放由宿主校验，玩家不直接填写配方。
//!
//! `brew rigid 20 flow 12` 投入一件物品的完整成分表，锅在规则时长后入账。
//! `rite 配方名 法阵半径 最低阶 罐距 加工毫秒 rigid 8 flow 2` 依次提供配方需求。
//! 未集齐时保留已经投入的成分，等待锅再次出料。集齐后按供料速率和加工时间预约。
//! 完成时只增加该配方的可领份数，`collect 配方名` 每次领取一份。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod codec;
mod store;
mod store_codec;
mod table;
mod table_codec;
mod tuning;
use mw_magic::{cauldron, Essence, Infusion, Spectrum, CAULDRON_MS, ESSENCE_COUNT};
use mw_rites::{check_circle, feed_finish_ms, FeedPlan, Source};
use mw_runtime::{BuildError, Builder, Context, Module, System, Wake};
use std::collections::BTreeMap;

pub use store::{EssenceStore, StoreView, STORE_ID};
pub use table::{InfusionTable, TableView, TABLE_ID};
pub use tuning::{MAX_CELLS, TABLE_TANK_T1, TABLE_TANK_T2};

/// 一级与二级注谐台方块。
pub const TABLE_BLOCKS: [&str; 2] = ["base:infusion_table_t1", "base:infusion_table_t2"];

/// 谐质存储终端方块。
pub const STORE_BLOCK: &str = "base:essence_terminal";

/// 仪式模块、系统与存档标识。
pub const MAGIC_ID: &str = "base:magic";
/// 创建空锅、仪式台与领取区。
pub struct MagicModule;
impl Module for MagicModule {
    fn id(&self) -> &'static str {
        MAGIC_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            [
                "base:essence_pot",
                "base:infusion_pedestal_center",
                "base:infusion_pedestal_side",
            ]
            .map(str::to_owned),
        )?;
        reg.kind("data");
        reg.ids(
            "data",
            Essence::ALL.map(|e| {
                let name = match e {
                    Essence::Heat => "blaze",
                    Essence::Ash => "cinder",
                    _ => e.key(),
                };
                format!("base:essence_{name}")
            }),
        )?;
        b.system(MagicSnapshot::default())
    }
}
/// 在制投入的原始成分与到期时间。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brew {
    /// 原始物品的成分。
    pub item: Spectrum,
    /// 本次出料时刻。
    pub at_ms: u64,
}
/// 正在等待成分、供料或加工的仪式。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ritual {
    /// 类型由宿主的配方表定义。
    pub recipe: String,
    /// 完整投入需求。
    pub need: Spectrum,
    /// 尚未转入仪式台的成分。
    pub missing: Spectrum,
    /// 供料与加工耗时之和。
    pub duration_ms: u64,
    /// 未集齐时不预约唤醒。
    pub at_ms: Option<u64>,
}
/// 仪式完成通知，领取接口独立扣账。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiteFinished {
    /// 产出来自哪个配方。
    pub recipe: String,
    /// 实际完成时刻。
    pub at_ms: u64,
}
/// 成分锅的可用资源、在制和待领产物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MagicSnapshot {
    /// 还在锅里的成分。
    pub held: Spectrum,
    /// 仍在分解的物品。
    pub brew: Option<Brew>,
    /// 当前仪式的需求与交期。
    pub ritual: Option<Ritual>,
    /// 每个配方完成且尚未领取的份数。
    pub ready: BTreeMap<String, u64>,
}
fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数字无效".into())
}
fn spec(words: &[&str]) -> Result<Spectrum, String> {
    if words.is_empty() || words.len() % 2 != 0 {
        return Err("成分不完整".into());
    }
    let mut s = Spectrum::default();
    let mut total = 0u32;
    for pair in words.chunks_exact(2) {
        let e = Essence::from_key(pair[0]).ok_or("未知成分")?;
        let n = num(pair[1])?;
        if n == 0 || s[e] > 0 {
            return Err("数量为零或重复成分".into());
        }
        total = total.checked_add(n).ok_or("成分过多")?;
        s[e] = n;
    }
    Ok(s)
}
fn supply(ritual: &mut Ritual, held: &mut Spectrum, now: u64) {
    let mut step = Infusion::new(ritual.missing);
    if step.pull(held) {
        ritual.at_ms = Some(now.saturating_add(ritual.duration_ms));
    }
    ritual.missing = step.missing();
}
impl MagicSnapshot {
    fn wake(&self) -> Wake {
        let brew = self.brew.as_ref().map(|b| b.at_ms);
        let ritual = self.ritual.as_ref().and_then(|r| r.at_ms);
        brew.into_iter()
            .chain(ritual)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }
    fn apply(&mut self, now: u64, text: &str) -> Result<u64, String> {
        let parts: Vec<_> = text.split_ascii_whitespace().collect();
        match parts.as_slice() {
            ["brew", words @ ..] => {
                if self.brew.is_some() {
                    return Err("锅正在分解".into());
                }
                let item = spec(words)?;
                cauldron(&self.held, &item).map_err(|e| format!("锅容量不足 {e:?}"))?;
                let at_ms = now.checked_add(CAULDRON_MS).ok_or("时钟溢出")?;
                if let Some(r) = self.ritual.as_ref().filter(|r| r.at_ms.is_none()) {
                    at_ms.checked_add(r.duration_ms).ok_or("仪式时钟溢出")?;
                }
                self.brew = Some(Brew { item, at_ms });
                Ok(at_ms)
            }
            ["rite", recipe, radius, tier, dist, craft, words @ ..] => {
                if self.ritual.is_some() || !mw_runtime::valid_id(recipe) {
                    return Err("仪式台忙或配方标识无效".into());
                }
                check_circle(num(radius)?, num(tier)?).map_err(|e| e.to_string())?;
                let jar = Source::jar(num(dist)?).ok_or("罐子不在供料范围内")?;
                let need = spec(words)?;
                let plan = FeedPlan {
                    steps: need.iter().map(|(e, n)| (e as usize, n)).collect(),
                    craft_ms: num(craft)?,
                };
                let duration_ms = feed_finish_ms(
                    &plan,
                    &std::array::from_fn::<_, ESSENCE_COUNT, _>(|_| jar.clone()),
                );
                self.brew
                    .as_ref()
                    .map_or(now, |b| b.at_ms)
                    .checked_add(duration_ms)
                    .ok_or("仪式时钟溢出")?;
                let mut r = Ritual {
                    recipe: recipe.to_string(),
                    need,
                    missing: need,
                    at_ms: None,
                    duration_ms,
                };
                supply(&mut r, &mut self.held, now);
                let due = r.at_ms.unwrap_or(0);
                self.ritual = Some(r);
                Ok(due)
            }
            ["collect", recipe] => {
                let amount = self.ready.get_mut(*recipe).ok_or("没有可领的产出")?;
                *amount -= 1;
                if *amount == 0 {
                    self.ready.remove(*recipe);
                }
                Ok(1)
            }
            _ => Err("未知仪式命令".into()),
        }
    }
}
impl System for MagicSnapshot {
    type Snapshot = Self;
    fn name(&self) -> &'static str {
        MAGIC_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:essence_pool", "base:rite_outputs"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let n = self.apply(
            now,
            std::str::from_utf8(bytes).map_err(|_| "仪式命令须为 UTF-8")?,
        )?;
        Ok(n.to_le_bytes().to_vec())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        if self.brew.as_ref().is_some_and(|b| b.at_ms <= now) {
            let b = self.brew.take().unwrap();
            self.held = cauldron(&self.held, &b.item).expect("投料时已检查，加工期间只会消耗");
            if let Some(r) = self.ritual.as_mut().filter(|r| r.at_ms.is_none()) {
                supply(r, &mut self.held, b.at_ms);
            }
            ctx.changed();
        }
        if let Some(at_ms) = self
            .ritual
            .as_ref()
            .and_then(|r| r.at_ms)
            .filter(|&at| at <= now)
        {
            let recipe = self.ritual.take().unwrap().recipe;
            *self.ready.entry(recipe.clone()).or_default() += 1;
            ctx.emit(RiteFinished { recipe, at_ms });
            ctx.changed();
        }
        self.wake()
    }
    fn snapshot(&self) -> Self {
        self.clone()
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知仪式版本".into());
        }
        Self::decode(bytes)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "magic",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["magic"],
    domains: &[MAGIC_ID, STORE_ID, TABLE_ID],
};

/// 谐质存储终端站点模块，供站点宿主装入。
pub struct EssenceStoreModule;
impl Module for EssenceStoreModule {
    fn id(&self) -> &'static str {
        STORE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [STORE_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<EssenceStore>::new(b.seed()))
    }
}

/// 注谐台站点模块，供站点宿主装入。
pub struct InfusionTableModule;
impl Module for InfusionTableModule {
    fn id(&self) -> &'static str {
        TABLE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", TABLE_BLOCKS.map(str::to_owned))?;
        b.system(mw_runtime::sites::Sites::<InfusionTable>::new(b.seed()))
    }
}
