//! 后期规则接线：各后期组的状态、命令、存档与只读视图，按组分文件。

mod armor;
mod armor_codec;
mod armor_state;
mod suit;
mod suit_codec;
mod suit_state;
mod tools;
mod tools_codec;
mod tools_state;

pub use armor::{ArmorLaterView, ArmorPieceView};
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
}

pub(crate) fn handles(op: &str) -> bool {
    tools::handles(op) || armor::handles(op) || suit::handles(op)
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
    Err(format!("未知装备命令：{op}"))
}

pub(crate) fn write(later: &Later, table: &MaterialTable, w: &mut Writer) {
    tools_codec::write(&later.tools, table, w);
    armor_codec::write(&later.armor, w);
    suit_codec::write(&later.suit, w);
}

pub(crate) fn read(r: &mut Reader<'_>, table: &MaterialTable) -> Result<Later, String> {
    Ok(Later {
        tools: tools_codec::read(r, table)?,
        armor: armor_codec::read(r)?,
        suit: suit_codec::read(r)?,
    })
}

pub(crate) fn view(later: &Later, table: &MaterialTable) -> LaterView {
    LaterView {
        tools: tools::view(&later.tools, table),
        armor: armor::view(&later.armor),
        suit: suit::view(&later.suit),
    }
}
