//! 后期工具组的状态与只读视图。

use mw_gear::tools_modular_tools_later::{
    chest_page, tooltip, LaterMolds, LaterShape, LaterTool, Melee, MeleeSlot, PatternChest,
    ShardBag,
};
use mw_gear::{MaterialTable, Pool, Shape, ToolState};
use std::collections::BTreeMap;

/// 一把后期工具：形状加磨损状态（性能公式与已有形状相同）。
pub(crate) struct LaterEntry {
    pub shape: LaterShape,
    pub state: ToolState,
}

/// 本组的全部运行状态。
#[derive(Default)]
pub(crate) struct ToolsLater {
    pub tools: BTreeMap<u32, LaterEntry>,
    pub molds: LaterMolds,
    pub pool: Pool,
    pub shards: ShardBag,
    pub melee: MeleeSlot,
    pub chest: PatternChest,
}

/// 单把后期工具的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaterToolView {
    /// 工具编号。
    pub id: u32,
    /// 形状键名（`mattock` 或 `cleaver`）。
    pub shape: String,
    /// 最终硬度等级。
    pub hardness: u8,
    /// 最终效率。
    pub efficiency: u32,
    /// 最大耐久。
    pub durability: u32,
    /// 当前磨损。
    pub wear: u32,
    /// 是否已损坏。
    pub broken: bool,
}

/// 本组只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolsLaterView {
    /// 后期工具，按编号升序。
    pub tools: Vec<LaterToolView>,
    /// 已压出铸模的形状键名。
    pub molds: Vec<String>,
    /// 熔池里的材料与微份数，按材料表顺序。
    pub pool: Vec<(String, u32)>,
    /// 碎片背包里的材料与个数，按材料表顺序。
    pub shards: Vec<(String, u32)>,
    /// 近战位当前手持，空位为 `None`。
    pub melee: Option<String>,
    /// 样板箱里的标识，升序。
    pub chest: Vec<String>,
}

pub(crate) fn melee_key(m: Melee) -> &'static str {
    match m {
        Melee::Sword => "sword",
        Melee::Spear => "spear",
        Melee::Cleaver => "cleaver",
    }
}

/// 样板箱可接收的全部标识：已有七形状与后期两形状的纸样、铸模。
pub(crate) fn chest_universe() -> Vec<String> {
    let keys = Shape::ALL
        .iter()
        .map(|s| s.key())
        .chain(LaterShape::ALL.iter().map(|s| s.key()));
    keys.flat_map(|k| [format!("base:pattern_{k}"), format!("base:mold_{k}")])
        .collect()
}

pub(crate) fn tool_of(e: &LaterEntry) -> LaterTool {
    LaterTool {
        shape: e.shape,
        blade: e.state.parts.blade.clone(),
        handle: e.state.parts.handle.clone(),
        binding: e.state.parts.binding.clone(),
    }
}

/// 取一把后期工具的属性提示文本：逐部件“部件:材质:特性,特性”，末尾 `dur=最大耐久`。
pub(crate) fn tip_text(t: &ToolsLater, table: &MaterialTable, id: u32) -> Result<String, String> {
    let e = t.tools.get(&id).ok_or("指定后期工具不存在")?;
    let (tips, dur) = tooltip(&tool_of(e), table).ok_or("工具材料数据无效")?;
    let mut lines: Vec<String> = tips
        .iter()
        .map(|p| format!("{:?}:{}:{}", p.part, p.material, p.traits.join(",")))
        .collect();
    lines.push(format!("dur={dur}"));
    Ok(lines.join(";"))
}

pub(crate) fn view(t: &ToolsLater, table: &MaterialTable) -> ToolsLaterView {
    let tools = t
        .tools
        .iter()
        .filter_map(|(&id, e)| {
            let s = tool_of(e).stats(table)?;
            Some(LaterToolView {
                id,
                shape: e.shape.key().to_string(),
                hardness: s.hardness,
                efficiency: s.efficiency,
                durability: s.durability,
                wear: e.state.wear,
                broken: e.state.is_broken(s.durability),
            })
        })
        .collect();
    let keyed = |f: &dyn Fn(&str) -> u32| -> Vec<(String, u32)> {
        table
            .iter()
            .map(|m| (m.key.clone(), f(&m.key)))
            .filter(|(_, n)| *n > 0)
            .collect()
    };
    let expected = chest_universe();
    ToolsLaterView {
        tools,
        molds: LaterShape::ALL
            .iter()
            .filter(|s| t.molds.has(**s))
            .map(|s| s.key().to_string())
            .collect(),
        pool: keyed(&|k| t.pool.micro(k)),
        shards: keyed(&|k| t.shards.count(k)),
        melee: t.melee.held().map(|m| melee_key(m).to_string()),
        chest: {
            let missing = t.chest.missing(&expected);
            let mut have: Vec<String> = expected
                .iter()
                .filter(|id| !missing.contains(&id.as_str()))
                .cloned()
                .collect();
            have.sort();
            debug_assert!(have.iter().all(|id| chest_page(id).is_some()));
            have
        },
    }
}
