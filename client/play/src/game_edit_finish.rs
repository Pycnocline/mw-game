//! 动作钩子之后的收尾：把请求的结果落回界面与世界标记，被拒的挖掘沿用直接写路径。

use crate::actions::{ActionResult, Reject, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_world::BlockPos;

impl VoxelGame {
    /// 动作钩子之后的收尾：标记被改写的格、提示、记下外部请求的结果，返回放下的格。
    pub(crate) fn finish_actions(
        &mut self,
        results: Vec<ActionResult>,
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> Option<BlockPos> {
        let mut placed = None;
        let held_now = survival.as_deref().and_then(|s| s.inv.held());
        for res in results {
            for &p in &res.changed {
                self.dim.streamer.mark_interactive(p);
                self.dim.streamer.mark_interactive(p.offset([0, 1, 0]));
                self.dim.streamer.mark_interactive(p.offset([0, -1, 0]));
            }
            match (res.tag, &res.outcome) {
                (Tag::Place { at, .. }, Ok(_)) => placed = Some(at),
                (Tag::Break { tool: Some(t), .. }, Ok(_)) => {
                    if let (Some(s), None) = (survival.as_deref(), held_now) {
                        if s.items.get(t.item).tool.is_some() {
                            let name = crate::i18n::item_def_name(s.items.get(t.item));
                            notices
                                .push(crate::i18n::tr_args("play.tool.broken", &[("name", &name)]));
                        }
                    }
                }
                // 触达与视线由玩家自己的射线判定过；这两类拒绝与修订过期都按未执行处理。
                (
                    Tag::Break { .. },
                    Err(Reject::OutOfReach | Reject::NoLineOfSight | Reject::Stale { .. }),
                ) => {}
                // 背包放不下整份掉落（或箱内物品）、工具门槛等：沿用旧行为，
                // 拆掉方块，掉落留在地上，容器里带数据的栈放不下则拒绝。
                (Tag::Break { at, block, tool }, Err(_)) => {
                    let mut survival = survival.as_deref_mut();
                    if self.direct_remove(at, Some(block), survival.as_deref_mut(), notices) {
                        self.direct_finish(at, Some(block), tool, survival, notices, true);
                    }
                }
                _ => {}
            }
            if res.tag == Tag::External {
                if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
                    state.actions.results.push(res);
                }
            }
        }
        placed
    }
}
