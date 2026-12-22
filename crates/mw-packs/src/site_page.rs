//! 站点页内容：宿主无关地描述“这座站点现在怎样、能按哪些按钮”。
//!
//! 只给稳定键和数值，文字由客户端本地化；按钮是一条站点命令（操作名与参数）。
//! 新增一种站点时在 [`describe_site`] 里登记自己的描述函数。

#[cfg(feature = "magic")]
mod altar;
#[cfg(feature = "husbandry")]
mod apiary;
#[cfg(feature = "machine")]
mod endgame;
#[cfg(feature = "blocks")]
mod expedition;
#[cfg(feature = "farm")]
mod farm;
#[cfg(feature = "farm")]
mod greenhouse;
#[cfg(feature = "research")]
mod industry_research;
#[cfg(feature = "magic")]
mod infusion;
#[cfg(feature = "magic")]
mod magic;
#[cfg(feature = "magic")]
mod magic_net;
#[cfg(feature = "plant")]
mod plant;
#[cfg(feature = "magic")]
mod research;
mod wire;

#[cfg(feature = "machine")]
pub use endgame::endgame_page;
#[cfg(feature = "plant")]
pub use plant::{gap_cell, plant_page};

use mw_runtime::World;
use std::borrow::Cow;

/// 一行的值：原样显示的文本，或需要本地化的键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteValue {
    /// 数字、清单等原样文本。
    Text(String),
    /// 状态词的稳定键，例如 `busy`。
    Key(Cow<'static, str>),
    /// 物品的稳定键，客户端换成物品名。
    Item(String),
    /// 流体的稳定键，客户端换成流体名。
    Fluid(String),
}

/// 一个按钮对应的站点命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteAction {
    /// 按钮的稳定键。
    pub key: Cow<'static, str>,
    /// 站点模块目标名。联机客户端解码出的按钮这三项为空，只回传 `key`。
    pub target: Cow<'static, str>,
    /// 操作名。
    pub op: Cow<'static, str>,
    /// 坐标之后的参数。
    pub args: Cow<'static, str>,
}

/// 一页站点内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SitePage {
    /// 站点种类键，例如 `lab`。
    pub kind: Cow<'static, str>,
    /// 状态行：行键与值。
    pub rows: Vec<(Cow<'static, str>, SiteValue)>,
    /// 按钮。
    pub actions: Vec<SiteAction>,
}

/// 取出按钮的键前缀，后接 `物品名:件数`。客户端据此发工厂的取出命令，不走站点命令。
pub const TAKE_PREFIX: &str = "take:";

impl SitePage {
    /// 把出货盘的内容列到页面上，每种一个取出按钮。
    pub fn add_stock(&mut self, stock: &[(String, u32)]) {
        for (item, n) in stock {
            self.actions.push(SiteAction {
                key: format!("{TAKE_PREFIX}{item}:{n}").into(),
                target: "".into(),
                op: "".into(),
                args: "".into(),
            });
        }
    }
}

/// 解开放入按钮的键（`put:物品名:件数`），客户端据此发工厂的放入命令。
pub fn parse_put(key: &str) -> Option<(&str, u32)> {
    let (item, n) = key.strip_prefix("put:")?.rsplit_once(':')?;
    Some((item, n.parse().ok()?))
}

/// 解开取出按钮的键。
pub fn parse_take(key: &str) -> Option<(&str, u32)> {
    let (item, n) = key.strip_prefix(TAKE_PREFIX)?.rsplit_once(':')?;
    Some((item, n.parse().ok()?))
}

/// 有站点页的方块名。联机客户端据此决定右键时向服务端查询。
pub fn has_site_page(block: &str) -> bool {
    match block {
        #[cfg(feature = "culture")]
        crate::LAB_TERMINAL_BLOCK => true,
        #[cfg(feature = "research")]
        crate::RESEARCH_BOARD_BLOCK => true,
        #[cfg(feature = "farm")]
        b if farm::is_block(b) => true,
        #[cfg(feature = "blocks")]
        b if expedition::is_block(b) => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::RESEARCH_BLOCK => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::BREW_BLOCK | mw_mod_magic::DISTILL_BLOCK | mw_mod_magic::FURNACE_BLOCK => {
            true
        }
        #[cfg(feature = "magic")]
        b if mw_mod_magic::TABLE_BLOCKS.contains(&b) => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::ALTAR_BLOCK => true,
        #[cfg(feature = "machine")]
        b if endgame::is_block(b) => true,
        #[cfg(feature = "plant")]
        b if plant::is_block(b) => true,
        #[cfg(feature = "magic")]
        name if magic_net::is_block(name) => true,
        #[cfg(feature = "husbandry")]
        mw_mod_husbandry::WOOD_BLOCK | mw_mod_husbandry::INDUSTRIAL_BLOCK => true,
        _ => {
            let _ = block;
            false
        }
    }
}

/// 描述 `pos` 处的站点；没有站点或该种类还没有页面时返回 `None`。
pub fn describe_site(sim: &World, pos: [i32; 3]) -> Option<SitePage> {
    #[cfg(feature = "culture")]
    if let Some(page) = lab(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "farm")]
    if let Some(page) = farm::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "blocks")]
    if let Some(page) = expedition::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = magic::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = altar::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = infusion::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = magic_net::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = research::page(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "research")]
    if let Some(page) = industry_research::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "husbandry")]
    if let Some(page) = apiary::describe(sim, pos) {
        return Some(page);
    }
    let _ = (sim, pos);
    None
}

/// `pos` 处页面上键为 `key` 的按钮；页面上没有的按钮不能按。
pub fn site_action(sim: &World, pos: [i32; 3], key: &str) -> Option<SiteAction> {
    describe_site(sim, pos)?
        .actions
        .into_iter()
        .find(|a| a.key == key)
}

#[cfg(feature = "culture")]
fn lab(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    use mw_mod_culture::{CultureSnapshot, CULTURE_ID};
    let (_, views) = sim.snapshot::<CultureSnapshot>()?;
    let view = views.get(&mw_runtime::BlockPos::new(x, y, z))?;
    let act = |key: &'static str, op: &'static str, args: &'static str| SiteAction {
        key: key.into(),
        target: CULTURE_ID.into(),
        op: op.into(),
        args: args.into(),
    };
    let stock: Vec<String> = view
        .stock
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let lab_state = match (&view.lab_stall, view.busy) {
        (Some(_), _) => "stalled",
        (None, true) => "busy",
        (None, false) => "idle",
    };
    let vat_state = if view.vat_stall.is_some() {
        "stalled"
    } else {
        "running"
    };
    let (known, total) = view.bank;
    let put = |item: String, n: u32| SiteAction {
        key: format!("put:{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    let mut supplies = Vec::new();
    if view.needs_strain() {
        supplies.extend(["yeast", "enzyme", "culture"].map(|s| put(format!("strain_{s}"), 1)));
    } else {
        supplies.push(act("strain_out", "remove", ""));
    }
    supplies
        .extend(mw_mod_culture::SUPPLY_ITEMS.map(|i| put(i.into(), mw_mod_culture::SUPPLY_BATCH)));
    let mut page = SitePage {
        kind: "lab".into(),
        rows: vec![
            ("bank".into(), SiteValue::Text(format!("{known} / {total}"))),
            ("lab".into(), SiteValue::Key(lab_state.into())),
            ("vat".into(), SiteValue::Key(vat_state.into())),
            ("colony".into(), SiteValue::Text(view.colony.to_string())),
            (
                "genomes".into(),
                SiteValue::Text(view.genomes.len().to_string()),
            ),
            (
                "stock".into(),
                if stock.is_empty() {
                    SiteValue::Key("empty".into())
                } else {
                    SiteValue::Text(stock.join("，"))
                },
            ),
        ],
        actions: vec![
            act("power_on", "power", "32 64"),
            act("power_off", "power", "0 0"),
            act("nutrient_on", "nutrient", "true"),
            act("nutrient_off", "nutrient", "false"),
        ],
    };
    page.actions.extend(supplies);
    Some(page)
}
