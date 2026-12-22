//! 每帧的驾驶：上下车、把按键交给载具、座位和视角跟着车走。
use super::{AWAY, SEAT_EYE};
use crate::game::VoxelGame;
use crate::survival::Survival;
use glam::Vec3;
use mw_fleet::Controls;
use mw_player::{raycast, FrameInput, WorldView};
use mw_world::BlockPos;

impl VoxelGame {
    /// 每帧一次，在玩家移动之前：推进载具，把移动输入交给正在开的那辆，处理右键核心。
    pub(crate) fn drive(
        &mut self,
        mut input: FrameInput,
        now_ms: u64,
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> FrameInput {
        if self.dim.spaces.yard.is_none() {
            return input;
        }
        self.check_driver(&mut input);
        self.click_core(&mut input, notices);
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return input;
        };
        let m = input.movement;
        if let Some(key) = yard.driving {
            let axis = |up: bool, down: bool| f32::from(u8::from(up)) - f32::from(u8::from(down));
            let controls = Controls {
                throttle: m.forward,
                steer: m.right,
                lift: axis(m.jump, m.sprint),
                brake: m.jump && m.forward == 0.0,
                manned: true,
            };
            yard.fleet.control(key, controls);
            input.movement = Default::default();
            input.sprint_pressed = false;
        }
        let world = self.dim.streamer.world();
        let spaces = &mut self.dim.spaces.spaces;
        let out = yard.fleet.step(world, spaces, &yard.catalog, now_ms);
        yard.turn_blades(now_ms);
        self.settle_outcome(out, survival.as_deref_mut());
        self.clear_wrecks(survival.as_deref_mut());
        self.return_strays(survival);
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return input;
        };
        if let Some(key) = yard.driving {
            match yard.seat(key) {
                Some((feet, yaw)) => {
                    self.player.look.yaw += turn(yard.yaw, yaw);
                    yard.yaw = yaw;
                    self.player.set_seat(Some((feet, SEAT_EYE)));
                }
                None => self.leave_vehicle(),
            }
        }
        input
    }

    /// 被传送、死亡或换维度的人不再算在车上；按一下潜行键下车。
    fn check_driver(&mut self, input: &mut FrameInput) {
        let dead = self.life.dom.rec().is_dead();
        let feet = self.player.body.pos;
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        let pressed = input.movement.sneak && !yard.sneak_down;
        yard.sneak_down = input.movement.sneak;
        let Some(key) = yard.driving else { return };
        let away = yard
            .seat(key)
            .is_none_or(|(at, _)| at.distance(feet) > AWAY);
        if away || dead {
            yard.driving = None;
            yard.fleet.control(key, Controls::default());
            self.player.set_seat(None);
        } else if pressed {
            self.leave_vehicle();
            input.movement.sneak = false;
        }
    }

    /// 看着载具右键：核心就坐上去，潜行时放回世界。地上的核心在这里出发。
    fn click_core(&mut self, input: &mut FrameInput, notices: &mut Vec<String>) {
        if self.driving().is_some() || !(input.use_pressed || input.attack_held) {
            return;
        }
        let (eye, way) = match self.dim.spaces.view {
            Some((eye, turn)) if self.dim.spaces.rider.current().is_some() => {
                let way = turn.apply([0.0, 0.0, -1.0]);
                (eye.map(|v| v as f32), way.map(|v| v as f32))
            }
            _ => {
                let eye = self.player.camera().eye.to_array();
                (eye, self.player.look.direction().to_array())
            }
        };
        let (eye, way) = (Vec3::from(eye), Vec3::from(way));
        let reach = self.player.cfg.reach;
        let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let ground = raycast(&world, eye, way, reach);
        let limit = ground.map_or(reach, |h| h.distance);
        let result = match self.dim.spaces.aim(&self.registry, eye, way, limit) {
            Some(a) => {
                let mine = self.dim.spaces.rider.current() == Some(a.key);
                let core = self
                    .dim
                    .spaces
                    .yard
                    .as_ref()
                    .and_then(|y| y.fleet.core(a.key));
                if !mine {
                    // 载具挡在前面，后面的地面挖不到也点不到。
                    input.attack_held = false;
                }
                if !std::mem::take(&mut input.use_pressed) {
                    return;
                }
                if core != Some(a.at) {
                    // 潜行时照常放方块，不打开。
                    let open = !input.movement.sneak && self.open_aboard(a.key, a.at);
                    input.use_pressed = mine && !open;
                    input.use_held &= !open;
                    return;
                }
                if input.movement.sneak {
                    self.park_vehicle(a.key).map(|_| ())
                } else {
                    self.drive_vehicle(a.key);
                    Ok(())
                }
            }
            None => {
                let Some(hit) = ground.filter(|_| input.use_pressed && !input.movement.sneak)
                else {
                    return;
                };
                let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
                let block = self.dim.streamer.world().block_or_air(at);
                let yard = self.dim.spaces.yard.as_ref();
                if !yard.is_some_and(|y| y.catalog.is_core(block)) {
                    return;
                }
                input.use_pressed = false;
                self.launch_vehicle(at).map(|_| ())
            }
        };
        input.use_held = false;
        if let Err(why) = result {
            notices.push(why);
        }
    }
}

/// 从一个朝向转到另一个，走近的那边。
fn turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}
