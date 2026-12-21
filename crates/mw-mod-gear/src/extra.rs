//! 单把工具的附加状态（改装件、坚韧计数、自愈计时）与带特性的最终性能。

use crate::system::GearSystem;
use mw_gear::tools_modular_tools_3::Mods;
use mw_gear::tools_tool_material_traits_later::{
    efficiency_with, traits_of, RegenClock, ToughCounter, Trait,
};
use mw_gear::{MaterialTable, Stats, ToolState};

/// 一把工具在基础部件之外的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ToolExtra {
    pub mods: Mods,
    pub tough: ToughCounter,
    pub regen: RegenClock,
}

/// 最终性能：基础部件数值先套改装件的百分比，再加轻巧的效率加成。
pub(crate) fn effective(
    table: &MaterialTable,
    tool: &ToolState,
    extra: Option<&ToolExtra>,
) -> Option<(Stats, Vec<Trait>)> {
    let base = tool.parts.stats(table)?;
    let traits = traits_of(table, &tool.parts.blade);
    let mut stats = match extra {
        Some(e) => e.mods.apply(&base),
        None => base,
    };
    stats.efficiency = efficiency_with(stats.efficiency, &traits);
    Some((stats, traits))
}

impl GearSystem {
    /// 指定工具的最终性能与特性。
    pub(crate) fn tool_stats(&self, id: u32) -> Result<(Stats, Vec<Trait>), String> {
        let tool = self.tools.get(&id).ok_or("指定工具不存在")?;
        effective(&self.table, tool, self.extras.get(&id)).ok_or_else(|| "工具材料数据无效".into())
    }

    /// 自愈：按游戏毫秒差回复磨损，分多次推进与一次推进结果相同。
    pub(crate) fn regen(&mut self, dt_ms: u64) {
        for (id, tool) in self.tools.iter_mut() {
            let Some(ex) = self.extras.get_mut(id) else {
                continue;
            };
            let traits = traits_of(&self.table, &tool.parts.blade);
            if ex.regen.advance(&traits, dt_ms, &mut tool.wear) > 0 {
                self.dirty = true;
            }
        }
    }
}
