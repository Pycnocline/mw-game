//! 单帧里与玩法包交互相关的拆分子步骤：生物攻击/交互、方块破坏与使用兜底。

use crate::dropped::Dropped;
use crate::game::VoxelGame;
use crate::pack_dispatch::{PackStepIO, MELEE_COOLDOWN_MS};
use crate::survival::Survival;
use crate::Mode;
use glam::DVec3;
use mw_player::{FrameInput, FrameOutput as PlayerOutput};
use mw_vitals::DamageSource;
use mw_world::environment::EnvironmentView;

pub(crate) struct StepFrameEnv<'a> {
    pub env: &'a EnvironmentView,
    pub player_pos: DVec3,
    pub player_eye: DVec3,
    pub player_sprinting: bool,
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
            player_sprinting: self.player_sprinting,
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
            fx.player_eye.as_vec3().to_array(),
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
        if mw_transport::item_of(&hit.kind_name).is_some() {
            // 载具先于玩法包处理：右键上去，左键收起。
            if input.use_pressed {
                return (false, self.board(hit.id));
            }
            let fresh = self.attack_cooldown_ms == 0;
            if fresh {
                self.take_vehicle(hit.id, s);
                self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
            }
            return (fresh, false);
        }
        // 创造模式一下清除任何生物。
        let creative = s.as_deref().is_some_and(|s| s.mode == Mode::Creative);
        if creative && input.attack_held {
            let fresh = self.attack_cooldown_ms == 0;
            if fresh {
                self.flash_actor(hit.id);
                self.dim.actors.kill_actor(hit.id);
                self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
            }
            return (fresh, false);
        }
        if hit.kind_name == crate::village::VILLAGER_KIND {
            return (false, self.meet_villager(hit.id, input, s));
        }
        let mut attacked = false;
        if input.attack_held && self.attack_cooldown_ms == 0 {
            let seen = self.seen_actor(hit.id);
            let before = self.dim.actors.motions.event_count;
            let mut io = fx.io(s.as_deref_mut());
            if self.dispatch_attack_actor(hit.id, &mut io) {
                self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
                attacked = true;
                self.life.pending_activity.attacks =
                    self.life.pending_activity.attacks.saturating_add(1);
                let pack_hurt = self.dim.actors.motions.event_count != before;
                self.hit_feedback_with_flag(hit.id, seen, !pack_hurt);
            }
        }
        let mut used = false;
        if input.use_pressed {
            let mut io = fx.io(s);
            used = self.dispatch_use_actor(hit.id, &mut io);
        }
        (attacked, used)
    }
}
