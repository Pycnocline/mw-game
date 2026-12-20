//! 玩家挖放：先尽量变成动作请求，由 `base:actions` 钩子经 `mw-actions` 提交；
//! 基础接线表达不了的情形仍走原来的直接写路径（见 `actions` 模块说明）。

use crate::actions::{Action, ActionResult, Reject, Req, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::game_interact::StepFrameEnv;
use crate::survival::{Hand, Mode, Survival};
use glam::IVec3;
use mw_player::{Camera, FrameInput, Hit, MiningEvent, UseAction};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

fn pos(c: IVec3) -> BlockPos {
    BlockPos::new(c.x, c.y, c.z)
}

/// 命中面法线对应的面编号：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
fn face_of(n: IVec3) -> Option<u8> {
    match n.to_array() {
        [1, 0, 0] => Some(0),
        [-1, 0, 0] => Some(1),
        [0, 1, 0] => Some(2),
        [0, -1, 0] => Some(3),
        [0, 0, 1] => Some(4),
        [0, 0, -1] => Some(5),
        _ => None,
    }
}

impl VoxelGame {
    /// 把一条请求放进队列，下一步由 `base:actions` 钩子按到达序执行。结果见 [`Self::take_action_results`]。
    pub fn queue_action(&mut self, action: Action) {
        if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
            state.actions.pending.push(Req {
                action,
                tag: Tag::External,
            });
        }
    }

    /// 取走已执行的外部请求的结果，按执行序。
    pub fn take_action_results(&mut self) -> Vec<ActionResult> {
        self.dim
            .simulation
            .edit(ACTIONS_ID)
            .map(|state| std::mem::take(&mut state.actions.results))
            .unwrap_or_default()
    }

    pub(crate) fn handle_mining_event(
        &mut self,
        mining: MiningEvent,
        input: &FrameInput,
        actor_attacked: bool,
        mut survival: Option<&mut Survival<'_>>,
        fx: &mut StepFrameEnv<'_>,
        requests: &mut Vec<Req>,
    ) {
        let MiningEvent::Break(cell) = mining else {
            return;
        };
        if actor_attacked {
            return;
        }
        let at = pos(cell);
        let block = self.dim.streamer.world().block(at);
        // 从容器转入空手持格的工具没有参与本次挖掘。
        let tool = survival.as_ref().and_then(|s| s.inv.held());
        let harvest =
            block.is_some_and(|b| mw_world::can_harvest(self.registry.harvest(b), input.held_tool));
        let eligible = match (survival.as_deref(), block) {
            (Some(s), Some(_)) => {
                // 创造模式瞬间破坏，不看采集门槛；生存模式要够格才走动作请求。
                s.mode == Mode::Creative || harvest
            }
            _ => false,
        };
        let mut pack_handled = None;
        if let (true, Some(b)) = (eligible, block) {
            // 玩法包先认领自己的方块（作物、食槽）：认领了就不再给基础掉落。
            let mut io = fx.io(survival.as_deref_mut());
            if !self.dispatch_break_block(at, b, &mut io) {
                requests.push(Req {
                    action: Action::Break {
                        pos: [at.x, at.y, at.z],
                        face: 0,
                    },
                    tag: Tag::Break { at, block: b, tool },
                });
                return;
            }
            pack_handled = Some(true);
        }
        if !self.direct_remove(at, block, survival.as_deref_mut(), fx.notices) {
            return;
        }
        let handled = match (pack_handled, block) {
            (Some(h), _) => h,
            (None, Some(b)) => {
                let mut io = fx.io(survival.as_deref_mut());
                self.dispatch_break_block(at, b, &mut io)
            }
            (None, None) => false,
        };
        self.direct_finish(at, block, tool, survival, fx.notices, harvest && !handled);
    }

    /// 原来的直接写路径之一：拆掉方块（容器里带数据的栈先转入背包）并标记。
    /// 创造模式、工具不足、玩法包认领的方块，以及动作请求被背包放不下拒绝时走这里。
    fn direct_remove(
        &mut self,
        at: BlockPos,
        block: Option<BlockId>,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> bool {
        if !self.mine_container(at, survival) {
            notices.push(crate::i18n::tr("play.container.take_first"));
            return false;
        }
        self.dim.streamer.mark_interactive(at);
        if let Some(b) = block {
            crate::doors::break_door_partner(self.dim.streamer.world_mut(), &*self.registry, at, b);
            self.dim.streamer.mark_interactive(at.offset([0, 1, 0]));
            self.dim.streamer.mark_interactive(at.offset([0, -1, 0]));
        }
        true
    }

    /// 直接写路径的收尾：生存里按采集门槛落一份掉落到地上，工具磨损一点。
    fn direct_finish(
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

    /// 右键放置。不改变状态族变体的放置（主手或副手，生存或创造）变成 `UseBlock` 请求，返回 `None`；
    /// 其余（没有命中面的放置）直接写世界并扣料，返回放下的格。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place_block(
        &mut self,
        action: Option<UseAction>,
        target: Option<Hit>,
        camera: &Camera,
        held: Option<BlockId>,
        hand: Hand,
        survival: Option<&mut Survival<'_>>,
        requests: &mut Vec<Req>,
    ) -> Option<BlockPos> {
        let (Some(UseAction::Place(cell)), Some(block)) =
            (action, self.block_to_place(action, target, camera, held))
        else {
            return None;
        };
        let at = pos(cell);
        let is_door = crate::doors::DoorIds::lookup(self.registry.as_ref())
            .is_some_and(|d| block == d.lower_closed);
        let body = self.player.body.aabb(&self.player.cfg);
        let overlap = |p: BlockPos| body.overlaps_cell(IVec3::new(p.x, p.y, p.z));
        // 主手、副手与创造模式都走 `UseBlock`；没有命中面的放置仍直接写。
        let in_hand = match hand {
            Hand::Main => survival
                .as_deref()
                .and_then(|s| s.held_block(&self.bindings)),
            Hand::Off => survival
                .as_deref()
                .and_then(|s| s.inv.off_held())
                .and_then(|o| self.bindings.block_of(o.item)),
        };
        // 状态族变体（台阶、半砖、火把……）也走 `UseBlock`：请求带上放置环境编码，
        // 由动作按同一规则选出变体，所以放下的方块须正是手持方块在这个环境下的变体。
        let ctx = target.map(|hit| self.placement_ctx(hit, camera));
        let via_action = survival.is_some()
            && match (in_hand, &ctx) {
                (Some(h), Some(ctx)) => self.registry.placement(h, ctx) == block,
                (h, None) => h == Some(block),
                _ => false,
            };
        if let (true, Some(hit), Some(ctx)) = (via_action, target, ctx) {
            let face = face_of(hit.normal)?;
            let click = pos(hit.cell);
            if click.offset(hit.normal.to_array()) == at {
                let world = self.dim.streamer.world();
                if is_door && !crate::doors::can_place_door(world, &*self.registry, at, overlap) {
                    return None;
                }
                requests.push(Req {
                    action: Action::UseBlock {
                        pos: [click.x, click.y, click.z],
                        face,
                        hand: u8::from(hand == Hand::Off),
                        look: ctx.to_code(),
                    },
                    tag: Tag::Place { at, door: is_door },
                });
                return None;
            }
        }
        let ok = if is_door {
            crate::doors::place_door(self.dim.streamer.world_mut(), &*self.registry, at, overlap)
        } else {
            self.set_block(at, block).is_some()
        };
        if !ok {
            return None;
        }
        self.dim.streamer.mark_interactive(at);
        if is_door {
            self.dim.streamer.mark_interactive(at.offset([0, 1, 0]));
        }
        if let Some(s) = survival {
            s.consume_from(hand);
        }
        Some(at)
    }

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
