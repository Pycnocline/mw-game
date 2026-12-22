//! 人不在这辆载具上，站在旁边也能拆它、往上加方块。
//!
//! 准星先碰到载具时，这一帧的左右键归它（见 `drive::click_core`），主世界里被挡住的方块不动。
//! 挖放本身和站在甲板上时是同一条路，坐标都是载具自己的。
use super::sight::Aim;
use crate::game::VoxelGame;
use crate::survival::{Hand, Survival};
use glam::Vec3;
use mw_player::{
    raycast, right_click, Camera, FrameInput, FrameOutput, Hit, Mining, MiningEvent, RepeatTimer,
    UseAction, WorldView,
};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 归旁边那辆载具的按键，以及挖到哪了。
#[derive(Default)]
pub(super) struct Outside {
    pub hands: Hands,
    mining: Mining,
    place: RepeatTimer,
    /// 这次按住右键是从放方块开始的，才会连着放。
    placing: bool,
}

/// 一帧里的左右键。
#[derive(Clone, Copy, Default)]
pub(super) struct Hands {
    pub dig: bool,
    pub press: bool,
    pub hold: bool,
}

impl Hands {
    /// 从输入里拿走左右键。
    pub fn take(input: &mut FrameInput) -> Self {
        Self {
            dig: std::mem::take(&mut input.attack_held),
            press: std::mem::take(&mut input.use_pressed),
            hold: std::mem::take(&mut input.use_held),
        }
    }
}

impl VoxelGame {
    /// 眼睛在哪、看着哪边，主世界坐标。
    pub(super) fn gaze(&self) -> (Vec3, Vec3) {
        match self.dim.spaces.view {
            Some((eye, turn)) if self.dim.spaces.rider.current().is_some() => {
                let way = turn.apply([0.0, 0.0, -1.0]);
                (eye.map(|v| v as f32).into(), way.map(|v| v as f32).into())
            }
            _ => (self.player.camera().eye, self.player.look.direction()),
        }
    }

    /// 移动之后、交出坐标之前：对准星碰到的那辆挖或放。返回是否有载具挡在主世界的目标前面。
    pub(in crate::spaces) fn work_outside(
        &mut self,
        (input, dt): (&FrameInput, f32),
        seen: Option<Hit>,
        held: (Option<BlockId>, Hand),
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> bool {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return false;
        };
        let hands = std::mem::take(&mut yard.outside.hands);
        if yard.fleet.is_empty() || yard.driving.is_some() || self.riding().is_some() {
            return false;
        }
        let (eye, way) = self.gaze();
        let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let ground = raycast(&world, eye, way, self.player.cfg.reach);
        let near = [seen, ground].into_iter().flatten();
        let limit = near.fold(self.player.cfg.reach, |m, h| m.min(h.distance));
        let mine = self.dim.spaces.rider.current();
        let aim = self.dim.spaces.aim(&self.registry, eye, way, limit);
        let aim = aim.filter(|a| Some(a.key) != mine);
        let Some(done) = self.handle(aim.as_ref(), hands, input, dt) else {
            return false;
        };
        let Some(aim) = aim else { return false };
        self.dim.spaces.note_aim(aim.key, &done);
        if self.remote_life.is_none() {
            self.edit_space(aim.key, &done, input, held, survival, notices);
        } else {
            self.edit_deck(aim.key, &done, input, held, notices);
        }
        true
    }

    /// 按键推进成一次挖或放，坐标是载具的。没有对着载具时清掉挖掘进度。
    fn handle(
        &mut self,
        aim: Option<&Aim>,
        hands: Hands,
        input: &FrameInput,
        dt: f32,
    ) -> Option<FrameOutput> {
        let host = &mut self.dim.spaces;
        let outside = &mut host.yard.as_mut()?.outside;
        let Some(aim) = aim else {
            outside.mining = Mining::default();
            outside.placing = false;
            return None;
        };
        let space = host.spaces.get(aim.key)?;
        let view = WorldView::new(space, &*self.registry);
        let dig = hands.dig && !input.holds_weapon;
        let mining = outside.mining.update(
            &view,
            &self.player.cfg,
            Some(&aim.hit),
            dig,
            input.creative_break,
            input.held_tool,
            dt,
        );
        let delay = self.player.cfg.place_repeat_delay;
        let fire = outside.place.tick(hands.press, hands.hold, delay, dt);
        if hands.press {
            outside.placing = input.holds_block;
        }
        outside.placing &= hands.press || hands.hold;
        let fire = fire && outside.placing;
        let pose = host.yard.as_ref()?.fleet.shown(aim.key)?;
        let action = fire.then(|| {
            // 人的身体换到载具坐标里，别把方块放进自己身上。
            let feet = host.rider.outer_feet(&self.player);
            let feet = Vec3::from(pose.point_in(feet).map(|v| v as f32));
            let body = self.player.body.aabb(&self.player.cfg);
            let body = body.translated(feet - self.player.body.pos);
            let sneak = input.movement.sneak && !self.player.body.flying;
            let body = (!input.block_passable).then_some(&body);
            right_click(&view, &aim.hit, sneak, input.holds_block, body)
        });
        let action = action.flatten().filter(|a| {
            // 新的一格不能埋进地里。
            let UseAction::Place(c) = a else { return false };
            let at = pose.point_out(c.to_array().map(|v| f64::from(v) + 0.5));
            let [x, y, z] = at.map(|v| v.floor() as i32);
            let there = self.dim.streamer.world().block(BlockPos::new(x, y, z));
            there.is_some_and(|b| !self.registry.is_solid(b))
        });
        let way = aim.way;
        Some(FrameOutput {
            steps: 0,
            report: Default::default(),
            camera: Camera {
                eye: aim.eye,
                yaw: way.x.atan2(-way.z),
                pitch: way.y.clamp(-1.0, 1.0).asin(),
                fov_scale: 1.0,
            },
            target: Some(aim.hit),
            mining,
            action,
        })
    }
}

/// 被载具挡住的主世界目标不再算数。
pub(in crate::spaces) fn hide(out: &mut FrameOutput) {
    (out.target, out.action, out.mining) = (None, None, MiningEvent::Idle);
}
