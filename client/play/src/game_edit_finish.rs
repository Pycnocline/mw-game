//! 动作钩子之后的收尾：把请求的结果落回界面与世界标记，被拒的挖掘按原因重试或提示，不再直接写世界。

use crate::actions::{Action, ActionResult, Reject, Req, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::{BREAK_NO_DROP, BREAK_TO_GROUND};
use mw_world::{BlockId, BlockPos};

impl VoxelGame {
    /// 直接写路径的收尾：生存里按采集门槛落一份掉落到地上，工具磨损一点。
    pub(crate) fn direct_finish(
        &mut self,
        at: BlockPos,
        block: Option<BlockId>,
        tool: Option<mw_items::ItemStack>,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
        drops: bool,
    ) {
        let (Some(s), Some(b)) = (survival, block) else {
            return;
        };
        if drops {
            if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                state
                    .base
                    .loose
                    .drop_broken(s.items, s.mode, &self.bindings, b, at);
            }
        }
        if s.mode != Mode::Survival {
            return;
        }
        let Some(held_stack) = tool.filter(|t| Some(*t) == s.inv.held()) else {
            return;
        };
        if s.items.get(held_stack.item).tool.is_none() {
            return;
        }
        match s.items.damage_tool(held_stack, 1) {
            Some(updated) => s.inv.inv.set(s.inv.selected, Some(updated)),
            None => {
                s.inv.inv.set(s.inv.selected, None);
                let name = crate::i18n::item_def_name(s.items.get(held_stack.item));
                notices.push(crate::i18n::tr_args("play.tool.broken", &[("name", &name)]));
            }
        }
    }

    /// 动作钩子之后的收尾：标记被改写的格、提示、记下外部请求的结果，返回放下的格。
    pub(crate) fn finish_actions(
        &mut self,
        results: Vec<ActionResult>,
        survival: Option<&mut Survival<'_>>,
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
                (Tag::Place { .. }, Err(Reject::Invalid(why)))
                    if why.starts_with("需要先完成研究")
                        || *why == mw_mod_terrain::NO_ROOM
                        || *why == mw_mod_terrain::BED_NO_ROOM =>
                {
                    notices.push((*why).to_owned());
                }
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
                // 背包放不下整份掉落：改成掉落落地再试一次，方块照拆。
                (
                    Tag::Break {
                        at,
                        block,
                        tool,
                        face: 0,
                    },
                    Err(Reject::NoSpace { .. }),
                ) => {
                    if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
                        let face = BREAK_TO_GROUND;
                        state.actions.pending.push(Req {
                            action: Action::Break {
                                pos: [at.x, at.y, at.z],
                                face,
                            },
                            tag: Tag::Break {
                                at,
                                block,
                                tool,
                                face,
                            },
                        });
                    }
                }
                // 兼容返回 WrongTool 的扩展域：只拆除、不产出。基础挖掘已直接按无掉落完成。
                (
                    Tag::Break {
                        at,
                        block,
                        tool,
                        face: 0,
                    },
                    Err(Reject::WrongTool),
                ) => {
                    if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
                        let face = BREAK_NO_DROP;
                        state.actions.pending.push(Req {
                            action: Action::Break {
                                pos: [at.x, at.y, at.z],
                                face,
                            },
                            tag: Tag::Break {
                                at,
                                block,
                                tool,
                                face,
                            },
                        });
                    }
                }
                // 掉落落地后仍放不下的只剩容器里带数据的栈：方块不动，提示先取出。
                (Tag::Break { .. }, Err(Reject::NoSpace { .. })) => {
                    notices.push(crate::i18n::tr("play.container.take_first"));
                }
                // 目标已不存在、无权或请求无效：状态未变，不再回退到直接写。
                (Tag::Break { .. }, Err(_)) => {}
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
