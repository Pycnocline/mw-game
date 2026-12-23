//! 每帧的驾驶：上下车、把按键交给载具、座位和视角跟着车走。
use super::outside::Hands;
use super::{AWAY, SEAT_EYE};
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_fleet::Controls;
use mw_mod_drops::DROPS_ID;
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
        self.use_kit(&mut input, survival.as_deref_mut(), notices);
        let decks = self.dim.spaces.ring_decks(now_ms);
        let pre_poses = self.space_drop_poses();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return input;
        };
        if let (Some(key), Some(levers)) = (yard.driving, yard.take_levers(&mut input)) {
            yard.fleet.control(key, levers);
        }
        yard.fleet.set_ring_decks(decks);
        let world = self.dim.streamer.world();
        let spaces = &mut self.dim.spaces.spaces;
        let out = yard.fleet.step(world, spaces, &yard.catalog, now_ms);
        yard.turn_blades(now_ms);
        let gone = out.gone.clone();
        self.settle_outcome(out, survival.as_deref_mut());
        if !gone.is_empty() {
            self.evacuate_gone_drops(&gone, &pre_poses);
        }
        self.clear_wrecks(survival.as_deref_mut());
        self.sync_works();
        self.join_docks();
        self.drop_spilled();
        if self.dim.simulation.state().settled.adrift() {
            self.dim.spaces.strays = true;
            if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
                state.settled.clear_adrift();
            }
        }
        self.return_strays(survival);
        self.follow_seat(now_ms);
        input
    }

    /// 坐着的人和视角跟着车走。
    pub(super) fn follow_seat(&mut self, now_ms: u64) {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        if let Some(key) = yard.driving {
            yard.know_craft(&self.dim.spaces.spaces, key);
            yard.read_gauge(key, now_ms);
            match yard.seat(key) {
                Some((feet, yaw)) => {
                    self.player.look.yaw += turn(yard.yaw, yaw);
                    yard.yaw = yaw;
                    self.player.set_seat(Some((feet, SEAT_EYE)));
                }
                None => self.leave_vehicle(),
            }
        }
    }

    /// 被传送、死亡或换维度的人不再算在车上；按一下潜行键下车。
    pub(super) fn check_driver(&mut self, input: &mut FrameInput) {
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
            .is_none_or(|(at, _)| at.distance(feet) > f64::from(AWAY));
        if away || dead {
            yard.driving = None;
            yard.fleet.control(key, Controls::default());
            self.player.set_seat(None);
            self.tell_left(key);
        } else if pressed {
            self.leave_vehicle();
            input.movement.sneak = false;
        }
    }

    /// 看着载具右键：核心就坐上去，潜行时放回世界。地上的核心在这里出发。
    pub(super) fn click_core(&mut self, input: &mut FrameInput, notices: &mut Vec<String>) {
        if !(input.use_pressed || input.use_held || input.attack_held) {
            return;
        }
        let (eye, way) = self.gaze();
        let reach = self.player.cfg.reach;
        let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let ground = raycast(&world, eye, way, reach);
        let limit = ground.map_or(reach, |h| h.distance);
        match self.dim.spaces.aim(&self.registry, eye, way, limit) {
            Some(a) => {
                let mine = self.dim.spaces.rider.current() == Some(a.key);
                let core = self
                    .dim
                    .spaces
                    .yard
                    .as_ref()
                    .and_then(|y| y.fleet.core(a.key));
                let pressed = input.use_pressed;
                // 潜行时照常放方块，不打开。
                let seated = self.driving().is_some();
                let busy = pressed
                    && (core == Some(a.at)
                        || !input.movement.sneak && self.open_aboard(a.key, a.at));
                if busy {
                    (input.use_pressed, input.use_held) = (false, false);
                }
                if !mine {
                    // 载具挡在前面，后面的地面挖不到也点不到，左右键都归它。
                    let hands = Hands::take(input);
                    if let Some(yard) = self.dim.spaces.yard.as_mut() {
                        yard.outside.hands = hands;
                    }
                }
                if !pressed || core != Some(a.at) || seated {
                    return;
                }
                match (self.remote_life.is_some(), input.movement.sneak) {
                    (true, true) => self.ask_park(a.key),
                    (true, false) => self.ask_board(a.key),
                    (false, false) => {
                        self.drive_vehicle(a.key);
                    }
                    (false, true) => {
                        if let Err(why) = self.park_vehicle(a.key) {
                            notices.push(why);
                        }
                    }
                }
            }
            None => {
                let clicks = input.use_pressed && !input.movement.sneak && self.driving().is_none();
                let Some(hit) = ground.filter(|_| clicks) else {
                    return;
                };
                let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
                let block = self.dim.streamer.world().block_or_air(at);
                let yard = self.dim.spaces.yard.as_ref();
                if !yard.is_some_and(|y| y.catalog.is_core(block)) {
                    return;
                }
                input.use_pressed = false;
                if self.remote_life.is_some() {
                    self.ask_launch(at);
                } else if let Err(why) = self.launch_vehicle(at) {
                    notices.push(why);
                }
            }
        }
        input.use_held = false;
    }
}

/// 从一个朝向转到另一个，走近的那边。
fn turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}
