//! 单帧里与玩法包交互相关的拆分子步骤：生物攻击/交互、方块破坏与使用兜底。

use crate::dropped::Dropped;
use crate::game::VoxelGame;
use crate::pack_dispatch::{PackStepIO, MELEE_COOLDOWN_MS};
use crate::survival::Survival;
use glam::{IVec3, Vec3};
use mw_player::{FrameInput, FrameOutput as PlayerOutput, MiningEvent};
use mw_vitals::DamageSource;
use mw_world::environment::EnvironmentView;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

fn pos(c: IVec3) -> BlockPos {
    BlockPos::new(c.x, c.y, c.z)
}

pub(crate) struct StepFrameEnv<'a> {
    pub env: &'a EnvironmentView,
    pub player_pos: Vec3,
    pub player_eye: Vec3,
    pub drops: &'a mut Vec<Dropped>,
    pub notices: &'a mut Vec<String>,
    pub pending_damage: &'a mut Vec<(DamageSource, u32)>,
}

impl StepFrameEnv<'_> {
    pub(crate) fn io<'a, 'b>(
        &'a mut self,
        survival: Option<&'a mut Survival<'b>>,
    ) -> PackStepIO<'a, 'b> {
        PackStepIO {
            survival,
            drops: self.drops,
            notices: self.notices,
            pending_damage: self.pending_damage,
            env: self.env,
            player_pos: self.player_pos,
            player_eye: self.player_eye,
        }
    }
}

impl VoxelGame {
    pub(crate) fn route_actor_interactions(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        survival: Option<&mut Survival<'_>>,
        fx: &mut StepFrameEnv<'_>,
    ) -> (bool, bool) {
        if !(input.attack_held || input.use_pressed) {
            return (false, false);
        }
        let actor_hit = self.hit_actor(
            fx.player_eye.to_array(),
            self.player.look.direction().to_array(),
            self.player.cfg.reach,
        );
        let Some(hit) = actor_hit else {
            return (false, false);
        };
        let closer = out.target.is_none_or(|bt| hit.distance < bt.distance);
        if !closer {
            return (false, false);
        }
        let mut s = survival;
        let mut attacked = false;
        if input.attack_held && self.attack_cooldown_ms == 0 {
            let mut io = fx.io(s.as_deref_mut());
            if self.dispatch_attack_actor(hit.id, &mut io) {
                self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
                attacked = true;
            }
        }
        let mut used = false;
        if input.use_pressed {
            let mut io = fx.io(s);
            used = self.dispatch_use_actor(hit.id, &mut io);
        }
        (attacked, used)
    }

    pub(crate) fn handle_mining_event(
        &mut self,
        mining: MiningEvent,
        input: &FrameInput,
        actor_attacked: bool,
        mut survival: Option<&mut Survival<'_>>,
        fx: &mut StepFrameEnv<'_>,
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
        if !self.mine_container(at, survival.as_deref_mut()) {
            fx.notices
                .push(crate::i18n::tr("play.container.take_first"));
            return;
        }
        self.dim.streamer.mark_interactive(at);
        if let Some(b) = block {
            crate::doors::break_door_partner(self.dim.streamer.world_mut(), &*self.registry, at, b);
            self.dim.streamer.mark_interactive(at.offset([0, 1, 0]));
            self.dim.streamer.mark_interactive(at.offset([0, -1, 0]));
        }
        let pack_handled = match block {
            Some(b) => {
                let mut io = fx.io(survival.as_deref_mut());
                self.dispatch_break_block(at, b, &mut io)
            }
            None => false,
        };
        if let (Some(s), Some(b)) = (survival, block) {
            if !pack_handled && mw_world::can_harvest(self.registry.harvest(b), input.held_tool) {
                if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                    state
                        .base
                        .loose
                        .drop_broken(s.items, s.mode, &self.bindings, b, at);
                }
            }
            if s.mode == crate::survival::Mode::Survival {
                if let Some(held_stack) = tool.filter(|t| Some(*t) == s.inv.held()) {
                    if s.items.get(held_stack.item).tool.is_some() {
                        match s.items.damage_tool(held_stack, 1) {
                            Some(updated) => s.inv.inv.set(s.inv.selected, Some(updated)),
                            None => {
                                s.inv.inv.set(s.inv.selected, None);
                                let name = crate::i18n::item_def_name(s.items.get(held_stack.item));
                                fx.notices.push(crate::i18n::tr_args(
                                    "play.tool.broken",
                                    &[("name", &name)],
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
}
