//! 动作钩子之后的收尾：把请求的结果落回界面与世界标记，被拒的挖掘按原因重试或提示，不再直接写世界。

use crate::actions::{Action, ActionResult, Reject, Req, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::BREAK_NO_DROP;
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
                state.base.loose.drop_broken(
                    self.registry.as_ref(),
                    s.items,
                    s.mode,
                    &self.bindings,
                    b,
                    at,
                );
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
                (Tag::Break { tool, .. }, Ok(_)) => {
                    if survival
                        .as_deref()
                        .is_some_and(|s| s.mode == Mode::Survival)
                    {
                        self.life.pending_activity.blocks_broken =
                            self.life.pending_activity.blocks_broken.saturating_add(1);
                    }
                    if let (Some(t), Some(s), None) = (tool, survival.as_deref(), held_now) {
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
                // 生存方块掉落一律落地；仍报空间不足的只剩容器里带数据的栈：方块不动，提示先取出。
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

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::{ItemStack, PlayerInv};
    use mw_player::{FrameInput, PlayerConfig};
    use mw_runtime::action::{ResKey, Scope};
    use mw_world::{BlockRegistry, Chunk, AIR};

    #[test]
    fn finish_actions_counts_only_accepted_survival_breaks() {
        let mut game = VoxelGame::new(7, Default::default()).unwrap();
        let (items, _) = game.shared_catalog();
        let block = game.registry().lookup("base:stone").unwrap();
        let at = BlockPos::new(1, 5, 1);
        let pick = ItemStack::new(items.id("wooden_pick").unwrap(), 1);
        let (mut inv, mut notices) = (PlayerInv::new(), Vec::new());
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let run =
            |g: &mut VoxelGame, s: &mut Survival<'_>, n: &mut Vec<String>, tool, face, out| {
                let pos = [at.x, at.y, at.z];
                let res = ActionResult {
                    op: 1,
                    action: Action::Break { pos, face },
                    outcome: out,
                    handoff: None,
                    tag: Tag::Break {
                        at,
                        block,
                        tool,
                        face,
                    },
                    changed: Vec::new(),
                };
                g.finish_actions(vec![res], Some(s), n);
            };
        // 生存持工具成功：+1 并提示工具损坏；空手成功：+1；创造成功：不累加。
        run(&mut game, &mut s, &mut notices, Some(pick), 0, Ok(vec![]));
        assert_eq!(game.life.pending_activity.blocks_broken, 1);
        let name = crate::i18n::item_def_name(items.get(pick.item));
        assert_eq!(
            notices,
            [crate::i18n::tr_args("play.tool.broken", &[("name", &name)])]
        );
        run(&mut game, &mut s, &mut notices, None, 0, Ok(vec![]));
        assert_eq!(game.life.pending_activity.blocks_broken, 2);
        s.mode = Mode::Creative;
        run(&mut game, &mut s, &mut notices, None, 0, Ok(vec![]));
        assert_eq!(game.life.pending_activity.blocks_broken, 2);
        // 拒绝不累加；WrongTool 重试仅在成功时 +1。
        s.mode = Mode::Survival;
        let stale = Reject::Stale {
            scope: Scope::whole("base:terrain"),
            expected: 1,
            actual: 2,
        };
        let no_space = Reject::NoSpace {
            key: ResKey::plain("base:dirt"),
            short: 1,
        };
        let rejects = [
            Reject::OutOfReach,
            Reject::NoLineOfSight,
            stale,
            Reject::Invalid("bad"),
            no_space,
            Reject::WrongTool,
        ];
        for r in rejects {
            run(&mut game, &mut s, &mut notices, Some(pick), 0, Err(r));
        }
        assert_eq!(game.life.pending_activity.blocks_broken, 2);
        let pending = &game
            .dim
            .simulation
            .edit(ACTIONS_ID)
            .unwrap()
            .actions
            .pending;
        assert_eq!(pending.len(), 1);
        assert!(matches!(
            pending[0].tag,
            Tag::Break {
                face: BREAK_NO_DROP,
                ..
            }
        ));
        run(
            &mut game,
            &mut s,
            &mut notices,
            Some(pick),
            BREAK_NO_DROP,
            Ok(vec![]),
        );
        assert_eq!(game.life.pending_activity.blocks_broken, 3);
    }

    #[test]
    fn frame_with_counts_broken_dirt_and_skips_rejected_chest() {
        let mut game = VoxelGame::new(7, Default::default()).unwrap();
        let (items, _) = game.shared_catalog();
        let dirt = game.registry().lookup("base:dirt").unwrap();
        let chest_id = game.registry().lookup("base:chest").unwrap();
        let (target, eye_h) = (BlockPos::new(2, 66, 0), PlayerConfig::default().eye_height);
        game.dim
            .streamer
            .world_mut()
            .insert_chunk(target.chunk(), Chunk::default());
        game.set_block(target, dirt).unwrap();
        let p = game.player_mut();
        (p.body.can_fly, p.body.flying) = (true, true);
        p.teleport(glam::Vec3::new(0.5, 66.5 - eye_h, 0.5));
        (p.look.yaw, p.look.pitch) = (std::f32::consts::FRAC_PI_2, 0.0);
        let pick = ItemStack::new(items.id("wooden_pick").unwrap(), 1);
        let worn = items.with_entry(pick, "tool.wear", Some(1u32.to_le_bytes().to_vec()));
        let mut inv = PlayerInv::new();
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let attack = FrameInput {
            attack_held: true,
            ..FrameInput::default()
        };
        assert!(
            (0..400).any(|_| {
                game.frame_with(&attack, 0.016, &mut s);
                game.block(target) == Some(AIR)
            }),
            "泥土应当被挖掉"
        );
        assert_eq!(game.life.pending_activity.blocks_broken, 1);
        game.life.pending_activity = mw_mod_diet::Activity::default();
        game.set_block(target, chest_id).unwrap();
        game.chest_at(target).unwrap().write().unwrap().give(worn);
        (0..s.inv.inv.len()).for_each(|i| s.inv.inv.set(i, Some(pick)));
        let notice = crate::i18n::tr("play.container.take_first");
        assert!(
            (0..400).any(|_| {
                let out = game.frame_with(&attack, 0.016, &mut s);
                assert_eq!(game.life.pending_activity.blocks_broken, 0);
                out.notices.contains(&notice)
            }),
            "应当触发容器拒挖提示"
        );
        assert_eq!(game.block(target), Some(chest_id));
    }
}
