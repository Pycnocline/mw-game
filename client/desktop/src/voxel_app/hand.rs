//! 每帧把玩家手上的情况交给第一人称的手。

use super::Play;
use crate::hand::View;
use glam::Vec3;
use mw_player::{FrameInput, ViewMode};
use mw_scene::voxel::held::Input;

impl Play {
    pub(super) fn update_hand(
        &mut self,
        out: &mw_play::FrameOutput,
        input: &FrameInput,
        (at, forward, up): (glam::DVec3, Vec3, Vec3),
        dt: f32,
    ) {
        let eye = at.as_vec3();
        let ui = &self.vui.ui;
        let (held, open) = (ui.player().held(), ui.open());
        let player = self.game.player();
        let velocity = player.body.vel;
        let walking = if player.body.on_ground {
            velocity.x.hypot(velocity.z)
        } else {
            0.
        };
        let aimed = out.target.is_some() && held.is_some();
        let motion = Input {
            key: 0,
            attack: input.attack_held && !open,
            used: out.placed.is_some() || (input.use_pressed && aimed && !open),
            eating: self.game.hunger_view().eating > 0.,
            walking,
            look: [player.look.yaw, player.look.pitch],
            dt,
        };
        let shown = self.overlay.shown
            && self.overlay.view == ViewMode::First
            && !self.command.active()
            && !out.vitals.dead;
        let view = View {
            held,
            items: ui.items(),
            eye,
            forward,
            up,
            shown,
            input: motion,
        };
        self.hand.update(&mut self.gpu, &self.game, view);
    }
}
