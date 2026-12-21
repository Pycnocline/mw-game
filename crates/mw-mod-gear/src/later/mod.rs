//! 后期规则接线：各后期组的状态、命令、存档与只读视图，按组分文件。

mod tools;
mod tools_codec;
mod tools_state;

pub use tools::{LaterToolView, ToolsLaterView};

use crate::commands::Parts;
use crate::system::GearSystem;
use mw_gear::MaterialTable;
use mw_runtime::{Reader, Writer};

/// 各后期组在装备系统里的附加状态。
#[derive(Default)]
pub(crate) struct Later {
    pub tools: tools::ToolsLater,
}

/// 后期组只读视图合集。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaterView {
    /// 鹤嘴锄与重劈刀一组。
    pub tools: ToolsLaterView,
}

pub(crate) fn handles(op: &str) -> bool {
    tools::handles(op)
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    if tools::handles(op) {
        return tools::exec(sys, op, parts);
    }
    Err(format!("未知装备命令：{op}"))
}

pub(crate) fn write(later: &Later, table: &MaterialTable, w: &mut Writer) {
    tools_codec::write(&later.tools, table, w);
}

pub(crate) fn read(r: &mut Reader<'_>, table: &MaterialTable) -> Result<Later, String> {
    Ok(Later {
        tools: tools_codec::read(r, table)?,
    })
}

pub(crate) fn view(later: &Later, table: &MaterialTable) -> LaterView {
    LaterView {
        tools: tools::view(&later.tools, table),
    }
}
