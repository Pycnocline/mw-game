//! 联机的载具：服务端推进物理，这里照它给的姿态摆放，出发、上下车和停车只发命令。
//!
//! 坐没坐上以服务端说的为准；下车在本机先做，免得等一个来回。
use super::Yard;
use crate::game::VoxelGame;
use crate::remote::RemoteCmd;
use crate::spaces::SpaceHost;
use crate::survival::Survival;
use glam::{DVec3, Vec3};
use mw_fleet::{Controls, Heading, Playback, VehicleAsk, VehicleFrame};
use mw_player::FrameInput;
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_space_walk::Rider;
use mw_world::{BlockPos, BlockRegistry, ChunkPos, Registry};

/// 往下找立足处找多深，格。与服务端核对位置时相同。
const BELOW: i32 = 2;

/// 命令里的操作号，与服务端一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Op {
    Launch,
    Board,
    Leave,
    Park,
    Deploy,
}

/// 联机才用到的那部分状态。
#[derive(Default)]
pub(super) struct Online {
    pub(super) playback: Playback,
    /// 刚下了哪辆。服务端知道之前，不再被它按回座位。
    left: Option<SpaceKey>,
    levers: Option<Controls>,
    /// 桨转动用的本机时钟，毫秒。
    clock_ms: f64,
}

/// 脚下是载具或大环时的位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckPose {
    /// 哪辆、哪座。
    pub space: u32,
    /// 脚底，格子坐标。
    pub feet: [f32; 3],
    /// 偏航，相对载具坐标的 -z。
    pub yaw: f32,
    /// 俯仰。
    pub pitch: f32,
}

impl VoxelGame {
    /// 收下服务端说的周围载具。返回可能刚被搬走或放回方块的区块，应尽快重新取。
    pub fn apply_remote_vehicles(&mut self, frame: &VehicleFrame) -> Vec<ChunkPos> {
        if self.remote_life.is_none() || frame.dim != self.dims.active().as_str() {
            return Vec::new();
        }
        self.life.pending_notices.extend(frame.told.clone());
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut() else {
            return Vec::new();
        };
        if frame.told.is_some() {
            yard.online.playback.unguess(&mut host.spaces);
        }
        let registry = &self.registry;
        let stirred = yard.online.playback.take(
            &mut yard.fleet,
            &mut host.spaces,
            &yard.catalog,
            frame,
            &|name| registry.lookup(name),
        );
        yard.online.playback.show(&mut yard.fleet, 0.0);
        yard.meter.told = Some(frame.gauge);
        let told = frame.driving.map(SpaceKey);
        if yard.online.left != told {
            yard.online.left = None;
        }
        let (now, left) = (yard.driving, yard.online.left);
        if told != now {
            if now.is_some() {
                self.leave_vehicle();
            }
            if let Some(key) = told.filter(|k| Some(*k) != left) {
                self.drive_vehicle(key);
            }
        }
        stirred.into_iter().collect()
    }

    /// 下一次问服务端时带什么。还没进场时为 `None`，不用问。
    pub fn vehicle_ask(&self) -> Option<VehicleAsk> {
        let yard = self.dim.spaces.yard.as_ref()?;
        self.remote_ready().then(|| VehicleAsk {
            controls: yard.driving.and(yard.online.levers),
            known: yard.online.playback.known(),
        })
    }

    /// 联机时的每帧驾驶，与单机的 `drive` 对应。
    pub(crate) fn remote_drive(
        &mut self,
        mut input: FrameInput,
        dt: f32,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> FrameInput {
        if self.dim.spaces.quiet() && !(input.use_pressed || input.attack_held) {
            return input;
        }
        self.check_driver(&mut input);
        self.click_core(&mut input, notices);
        self.use_kit(&mut input, survival, notices);
        let mut now_ms = 0;
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            yard.online.levers = yard.take_levers(&mut input);
            yard.online.playback.show(&mut yard.fleet, dt);
            yard.online.clock_ms += f64::from(dt.max(0.0)) * 1000.0;
            now_ms = yard.online.clock_ms as u64;
            yard.turn_blades(now_ms);
        }
        self.follow_seat(now_ms);
        input
    }

    pub(super) fn ask_launch(&mut self, core: BlockPos) {
        self.ask_vehicle(Op::Launch, 0, [core.x, core.y, core.z]);
    }

    /// 放下手里的整车，扣不扣物品、放不放得下由服务端定。
    pub(super) fn ask_deploy(&mut self, at: BlockPos, heading: Heading) {
        let facing = u32::from(heading.code());
        self.ask_vehicle(Op::Deploy, facing, [at.x, at.y, at.z]);
    }

    pub(super) fn ask_board(&mut self, key: SpaceKey) {
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            yard.online.left = None;
        }
        self.ask_vehicle(Op::Board, key.0, [0; 3]);
    }

    pub(super) fn ask_park(&mut self, key: SpaceKey) {
        self.ask_vehicle(Op::Park, key.0, [0; 3]);
    }

    /// 本机已经下了车，联机时告诉服务端。
    pub(super) fn tell_left(&mut self, key: SpaceKey) {
        if self.remote_life.is_none() {
            return;
        }
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            yard.online.left = Some(key);
        }
        self.ask_vehicle(Op::Leave, 0, [0; 3]);
    }

    fn ask_vehicle(&mut self, op: Op, id: u32, pos: [i32; 3]) {
        let op = op as u8;
        self.push_remote_use(RemoteCmd::Vehicle { op, id, pos });
    }

    /// 断线、换维度或重新入场：手里的载具全部作废。
    pub(crate) fn forget_vehicles(&mut self) {
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut() else {
            return;
        };
        yard.online
            .playback
            .clear(&mut yard.fleet, &mut host.spaces);
        yard.online.left = None;
        let seated = yard.driving.take().is_some();
        if host.rider.current().is_some() {
            host.step_out();
        }
        if seated {
            self.player.set_seat(None);
        }
    }

    /// 站在哪辆载具或哪座大环的哪里，坐着也算。在车上跳得太高、脚下没有甲板时不算，与服务端同一条规矩。
    pub fn deck_pose(&self) -> Option<DeckPose> {
        let host = &self.dim.spaces;
        let yard = host.yard.as_ref()?;
        if let Some(key) = yard.driving {
            let core = yard.fleet.core(key)?;
            let north = super::aboard::north(&yard.fleet.shown(key)?);
            return Some(DeckPose {
                space: key.0,
                feet: [
                    core.x as f32 + 0.5,
                    core.y as f32 + 1.0,
                    core.z as f32 + 0.5,
                ],
                yaw: self.player.look.yaw - north,
                pitch: self.player.look.pitch,
            });
        }
        let key = host.rider.current()?;
        let inner = host.stash?.inner;
        let ring = host.rings.contains_key(&key);
        (ring || stands(host.spaces.get(key)?, &self.registry, inner.pos.as_vec3())).then(|| {
            DeckPose {
                space: key.0,
                feet: inner.pos.as_vec3().to_array(),
                yaw: inner.look.yaw,
                pitch: inner.look.pitch,
            }
        })
    }

    /// 载具或大环上的一点此刻画在世界哪里。看不到那辆、那座时为 `None`。
    pub fn deck_point(&self, space: u32, feet: [f32; 3]) -> Option<DVec3> {
        let (key, feet) = (SpaceKey(space), feet.map(f64::from));
        let at = match self.dim.spaces.placed(key) {
            Some(ring) => ring.point_out(feet),
            None => {
                let yard = self.dim.spaces.yard.as_ref()?;
                yard.fleet.shown(key)?.point_out(feet)
            }
        };
        Some(DVec3::from(at))
    }

    /// 服务端没采纳本机报的位置，退回它认的地方。`deck` 是它认为玩家站着的载具或大环，和格子坐标。
    pub fn correct_position(&mut self, feet: [f32; 3], deck: Option<(u32, [f32; 3])>) {
        // 坐着的人跟着座位，不用退。
        if self.driving().is_some() {
            return;
        }
        let host = &mut self.dim.spaces;
        let on = host.rider.current().map(|k| k.0);
        if let (Some((space, at)), Some(stash)) = (deck, host.stash.as_mut()) {
            if on == Some(space) {
                let at = Vec3::from_array(at).as_dvec3();
                (stash.inner.pos, stash.inner.previous) = (at, at);
                stash.inner.vel = Vec3::ZERO;
                return;
            }
        }
        if let Some((space, at)) = deck {
            let look = self.player.look;
            if self
                .dim
                .spaces
                .put_on_ring(SpaceKey(space), Vec3::from_array(at), look)
            {
                return;
            }
        }
        let shown = deck.and_then(|(space, at)| self.deck_point(space, at));
        self.dim.spaces.rider = Rider::default();
        self.dim.spaces.stash = None;
        self.player
            .teleport(shown.unwrap_or(Vec3::from_array(feet).as_dvec3()));
    }
}

impl SpaceHost {
    /// 借出本机先画的挖放。
    pub(in crate::spaces) fn with_guesses(&mut self, act: impl FnOnce(&mut Playback, &mut Spaces)) {
        if let Some(yard) = self.yard.as_mut() {
            act(&mut yard.online.playback, &mut self.spaces);
        }
    }
}

impl Yard {
    /// 坐着时把移动输入换成驾驶操作，人不再走动。
    pub(super) fn take_levers(&self, input: &mut FrameInput) -> Option<Controls> {
        self.driving?;
        let m = std::mem::take(&mut input.movement);
        input.sprint_pressed = false;
        let axis = |up: bool, down: bool| f32::from(u8::from(up)) - f32::from(u8::from(down));
        Some(Controls {
            throttle: m.forward,
            steer: m.right,
            lift: axis(m.jump, m.sprint),
            brake: m.jump && m.forward == 0.0,
            manned: true,
        })
    }
}

/// 脚下几格之内有方块可踩，跳起来和站在方块边上的都算。
fn stands(space: &Space, registry: &Registry, feet: Vec3) -> bool {
    let at = feet.floor().as_ivec3();
    (-1..=1).any(|x| {
        (-1..=1).any(|z| {
            (-BELOW..=0).any(|y| {
                let p = BlockPos::new(at.x + x, at.y + y, at.z + z);
                registry.is_solid(space.get(p))
            })
        })
    })
}
