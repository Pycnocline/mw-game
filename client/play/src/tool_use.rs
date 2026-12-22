//! 手持工具右键方块：判断交给 `mw-factory-host` 的通用钩子，拆除沿用挖掘那一套规则。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{Hit, MiningEvent};
#[cfg(feature = "factory")]
use mw_world::BlockRegistry;

impl VoxelGame {
    /// 手持工具对 `hit` 指着的方块使用是否有效果。没有工厂线时一律没有。
    #[cfg_attr(not(feature = "factory"), allow(unused_variables))]
    fn tool_applies(&self, hit: Hit, survival: Option<&Survival<'_>>) -> bool {
        #[cfg(feature = "factory")]
        {
            let c = hit.cell;
            let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
            let block = self.block(mw_world::BlockPos::new(c.x, c.y, c.z));
            let def = block.and_then(|id| self.registry.def(id));
            held.zip(def).is_some_and(|(item, def)| {
                mw_factory_host::tool_use(&item.key, &def.name)
                    == Some(mw_factory_host::ToolEffect::Dismantle)
            })
        }
        #[cfg(not(feature = "factory"))]
        false
    }

    /// 联机取芯与工具走同一条使用命令。
    #[cfg_attr(not(feature = "factory"), allow(unused_variables))]
    fn cores(&self, hit: Hit, survival: Option<&Survival<'_>>) -> bool {
        #[cfg(feature = "factory")]
        {
            let c = hit.cell;
            let pos = mw_world::BlockPos::new(c.x, c.y, c.z);
            self.core_sample_at(pos, survival).is_some()
        }
        #[cfg(not(feature = "factory"))]
        false
    }

    /// 单机：本帧右键用工具拆方块时，当作一次挖掘事件处理（同样的掉落与权限路径）；
    /// 否则原样返回本帧的挖掘事件。右键已用在生物身上时不拆。
    pub(crate) fn tool_mining(
        &self,
        mining: MiningEvent,
        (use_pressed, used_actor): (bool, bool),
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
    ) -> MiningEvent {
        match target {
            Some(hit)
                if use_pressed
                    && !used_actor
                    && !matches!(mining, MiningEvent::Break(_))
                    && self.tool_applies(hit, survival) =>
            {
                MiningEvent::Break(hit.cell)
            }
            _ => mining,
        }
    }

    /// 联机：只发使用命令，服务端用同一钩子判断并拆除；本机不预测。返回右键是否已有去处。
    pub(crate) fn pick_remote_tool(
        &mut self,
        use_pressed: bool,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let applies = |h: Hit| self.tool_applies(h, survival) || self.cores(h, survival);
        let Some(hit) = target.filter(|&h| use_pressed && applies(h)) else {
            return false;
        };
        let pos = hit.cell.to_array();
        self.push_remote_use(crate::remote::RemoteCmd::ToolUse { pos });
        true
    }
}
