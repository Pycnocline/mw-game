//! 后期规则接线：各后期组的状态、命令、存档与只读视图，按组分文件。

mod area;
mod area_codec;
mod area_modes;
mod area_run;
mod area_state;
mod armor;
mod armor_codec;
mod armor_state;
mod bp;
mod bp_codec;
mod bp_host;
mod bp_state;
mod suit;
mod suit_codec;
mod suit_state;
mod tools;
mod tools_codec;
mod tools_state;

pub use area::{AreaBuilderView, AreaLaterView};
pub use armor::{ArmorLaterView, ArmorPieceView};
pub use bp::{BlueprintLaterView, ProjectionView};
pub use suit::{SuitLaterView, SuitPartView};
pub use tools::{LaterToolView, ToolsLaterView};

use crate::commands::Parts;
use crate::system::GearSystem;
use mw_gear::MaterialTable;
use mw_runtime::{Reader, Writer};

/// 各后期组在装备系统里的附加状态。
#[derive(Default)]
pub(crate) struct Later {
    pub tools: tools::ToolsLater,
    pub armor: armor_state::ArmorLater,
    pub suit: suit_state::SuitLater,
    pub area: area_state::AreaLater,
    pub bp: bp_state::BpLater,
}

/// 后期组只读视图合集。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaterView {
    /// 鹤嘴锄与重劈刀一组。
    pub tools: ToolsLaterView,
    /// 整件护甲一组。
    pub armor: ArmorLaterView,
    /// 动力服一组。
    pub suit: SuitLaterView,
    /// 区域建造器一组。
    pub area: AreaLaterView,
    /// 蓝图与投影一组。
    pub blueprint: BlueprintLaterView,
}

pub(crate) fn handles(op: &str) -> bool {
    tools::handles(op)
        || armor::handles(op)
        || suit::handles(op)
        || area::handles(op)
        || bp::handles(op)
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    if tools::handles(op) {
        return tools::exec(sys, op, parts);
    }
    if armor::handles(op) {
        return armor::exec(sys, now_ms, op, parts);
    }
    if suit::handles(op) {
        return suit::exec(sys, now_ms, op, parts);
    }
    if area::handles(op) {
        return area::exec(sys, now_ms, op, parts);
    }
    if bp::handles(op) {
        return bp::exec(sys, now_ms, op, parts);
    }
    Err(format!("未知装备命令：{op}"))
}

pub(crate) fn write(later: &Later, table: &MaterialTable, w: &mut Writer) {
    tools_codec::write(&later.tools, table, w);
    armor_codec::write(&later.armor, w);
    suit_codec::write(&later.suit, w);
    area_codec::write(&later.area, w);
    bp_codec::write(&later.bp, w);
}

pub(crate) fn read(r: &mut Reader<'_>, table: &MaterialTable) -> Result<Later, String> {
    Ok(Later {
        tools: tools_codec::read(r, table)?,
        armor: armor_codec::read(r)?,
        suit: suit_codec::read(r)?,
        area: area_codec::read(r)?,
        bp: bp_codec::read(r)?,
    })
}

pub(crate) fn view(later: &Later, table: &MaterialTable, now_ms: u64) -> LaterView {
    LaterView {
        tools: tools::view(&later.tools, table),
        armor: armor::view(&later.armor),
        suit: suit::view(&later.suit),
        area: area::area_view(&later.area, now_ms),
        blueprint: bp::bp_view(&later.bp),
    }
}
