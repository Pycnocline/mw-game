//! 每帧的移动：在主世界走，或在附着空间里走，并处理两者之间的切换。
use super::{SpaceHost, Stash};
use crate::game::VoxelGame;
use crate::survival::{Hand, Survival};
use glam::{IVec3, Vec3};
use mw_player::{
    Carried, FrameInput, FrameOutput, Medium, MiningEvent, MoveInput, Player, Surface, UseAction,
    VoxelView, WorldView,
};
use mw_space::Grid;
use mw_space_walk::{Rider, SurfaceConstraint};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 熔星炉维修环使用的显式可移除磁力靴约束（决策 0011 §5.1）。
/// 熔星炉本身转速很慢（周期 240 s，ω²r ≈ 0.048），绕圆边与环顶巡检须显式开启此约束。
const FORGE_MAG_BOOTS: SurfaceConstraint = SurfaceConstraint::mag_boots(32.0, 0.5);

/// 主世界用来推人、找落脚处和挡镜头的视图：没载入的地方当空气。
///
/// 走路的视图把没载入当实心，免得掉进还没生成的地面；用它来推人，会把环上的人从虚无里挤开。
pub(crate) struct Loaded<'a, W: BlockAccess, R: BlockRegistry>(pub(crate) WorldView<'a, W, R>);

impl<W: BlockAccess, R: BlockRegistry> VoxelView for Loaded<'_, W, R> {
    fn medium(&self, c: IVec3) -> Medium {
        match self.0.world.block(BlockPos::new(c.x, c.y, c.z)) {
            None => Medium::Air,
            Some(_) => self.0.medium(c),
        }
    }

    fn solid_height(&self, c: IVec3) -> f32 {
        self.0.solid_height(c)
    }

    fn surface(&self, c: IVec3) -> Surface {
        self.0.surface(c)
    }

    fn current(&self, c: IVec3) -> glam::Vec2 {
        self.0.current(c)
    }
}

impl SpaceHost {
    /// 一帧开头：玩家还在上一帧交出去的位置，就换回格子坐标；被传送走了就算离开空间。
    fn restore(&mut self, player: &mut Player) {
        let Some(Stash {
            inner,
            shown,
            on_ground,
            crouching,
        }) = self.stash.take()
        else {
            return;
        };
        // 脚下的载具放回了世界，或撞没了：人留在主世界的原处。
        let gone = |k| self.spaces.get(k).is_none();
        if self.rider.current().is_none_or(gone) {
            self.rider = Rider::default();
            return;
        }
        let Some(shown) = shown else {
            player.carry(inner);
            player.body.on_ground = on_ground;
            player.body.crouching = crouching;
            return;
        };
        if player.body.pos != shown.pos {
            self.rider = Rider::default();
            return;
        }
        // 别处改过的速度（击退）和视角补到格子坐标里。
        let kick = player.body.vel - shown.vel;
        let look = player.look;
        player.carry(inner);
        if kick != Vec3::ZERO {
            player.body.vel += self.rider.turn_in(player, kick);
        }
        let limit = player.cfg.pitch_limit;
        let pitch = player.look.pitch + look.pitch - shown.look.pitch;
        player.look.pitch = pitch.clamp(-limit, limit);
        player.look.yaw += look.yaw - shown.look.yaw;
    }

    /// 一帧结尾：记下格子坐标，把主世界坐标交给其余部分。
    fn stow(&mut self, player: &mut Player) {
        if self.rider.current().is_none() {
            return;
        }
        let inner = Carried {
            pos: player.body.pos,
            previous: player.previous(),
            vel: player.body.vel,
            look: player.look,
        };
        let shown = self.rider.outer(player);
        player.carry(shown);
        self.stash = Some(Stash {
            inner,
            shown: Some(shown),
            on_ground: player.body.on_ground,
            crouching: player.body.crouching,
        });
    }
}

impl VoxelGame {
    /// 玩家走一帧。没有附着空间时就是在主世界走。
    ///
    /// 在空间里时，那里的挖放当场做完；返回的准星和动作都清空，后面的步骤不会拿格子坐标去改主世界。
    pub(crate) fn walk(
        &mut self,
        input: &FrameInput,
        dt: f32,
        now_ms: u64,
        held: (Option<BlockId>, Hand),
        mut survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> FrameOutput {
        self.dim.spaces.now_ms = now_ms;
        self.dim.spaces.target = None;
        self.dim.spaces.block_cue = None;
        self.dim.spaces.flying = self.player.body.flying;
        #[cfg(feature = "factory")]
        self.turn_rotors(now_ms);
        if self.dim.spaces.quiet() {
            self.dim.spaces.view = None;
            self.forget_stance();
            let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
            let mut out = self.player.update(&world, input, dt);
            if self.clamp_player_horizontal(now_ms, notices) {
                out.camera = self.player.camera();
            }
            return out;
        }
        self.lean_view(dt);
        let free_to_walk =
            !self.player.body.flying && self.riding().is_none() && self.driving().is_none();
        let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let host = &mut self.dim.spaces;
        host.restore(&mut self.player);
        let current = host.rider.current();
        let (ring_step, mut out) = {
            let nearby = host.nearby(now_ms);
            let here = nearby.iter().find(|n| Some(n.key) == current);
            match here {
                Some(n) if matches!(n.placed.grid, Grid::Ring(_)) && free_to_walk => {
                    let key = n.key;
                    let saved_body = self.player.body.clone();
                    let saved_prev = self.player.previous();
                    let no_move = FrameInput {
                        movement: MoveInput {
                            sneak: input.movement.sneak,
                            ..MoveInput::default()
                        },
                        ..*input
                    };
                    let view = n.view(&*self.registry);
                    let out = self.player.update(&view, &no_move, dt);
                    let look = self.player.look;
                    self.player.body = saved_body;
                    self.player.carry(Carried {
                        pos: self.player.body.pos,
                        previous: saved_prev,
                        vel: self.player.body.vel,
                        look,
                    });
                    (Some(key), out)
                }
                Some(n) => (
                    None,
                    self.player.update(&n.view(&*self.registry), input, dt),
                ),
                None => (None, self.player.update(&world, input, dt)),
            }
        };
        if let Some(key) = ring_step {
            let now = mw_motion::Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
            let ext_g = self.dim.spaces.rider.external_gravity();
            let constraint = if self.dim.spaces.owners.contains_key(&key) {
                Some(FORGE_MAG_BOOTS)
            } else {
                self.dim.spaces.rider.constraint()
            };
            let mut rider = std::mem::take(&mut self.dim.spaces.rider);
            let nearby_step = self.dim.spaces.nearby(now_ms);
            if let Some(ring_near) = nearby_step.iter().find(|x| x.key == key) {
                let sample = self
                    .dim
                    .spaces
                    .rings
                    .get(&key)
                    .and_then(|ring| ring.frame_sample(now, ext_g))
                    .map_or_else(
                        || ring_near.frame_sample(now_ms, ext_g, [0.0; 3]),
                        |(_, s)| s,
                    );
                rider.step_ring_physics_with(
                    &mut self.player,
                    ring_near,
                    &sample,
                    &input.movement,
                    constraint,
                    &*self.registry,
                    dt,
                );
            }
            self.dim.spaces.rider = rider;
            out.camera = self.player.camera();
        }
        // 坐着时跟着座位，不换空间。
        if self.riding().is_none() && self.driving().is_none() {
            let mut rider = std::mem::take(&mut self.dim.spaces.rider);
            let nearby = self.dim.spaces.nearby(now_ms);
            rider.update(
                &mut self.player,
                &nearby,
                &Loaded(world),
                &*self.registry,
                dt,
            );
            self.dim.spaces.rider = rider;
        }
        let seen = out.target;
        if let Some(key) = current {
            self.dim.spaces.note_aim(key, &out);
            if let Some(UseAction::Use(c)) = out.action {
                self.open_aboard(key, BlockPos::new(c.x, c.y, c.z));
            }
            if self.remote_life.is_none() {
                let own = survival.as_deref_mut();
                self.edit_space(key, &out, input, held, own, notices);
            } else {
                self.edit_deck(key, &out, input, held, notices);
            }
            (out.target, out.action, out.mining) = (None, None, MiningEvent::Idle);
        }
        let (eye, turn) = self.dim.spaces.rider.camera(&self.player);
        self.dim.spaces.view = Some((eye, turn));
        self.note_stance(dt);
        if self.work_outside((input, dt), seen, held, survival, notices) {
            super::fleet::hide(&mut out);
        }
        if self.dim.spaces.rider.current().is_some() {
            self.dim.spaces.stow(&mut self.player);
            out.camera = self.player.camera();
            out.camera.eye = Vec3::from(eye.map(|v| v as f32));
            (out.camera.yaw, out.camera.pitch) = (self.player.look.yaw, self.player.look.pitch);
        } else if self.clamp_player_horizontal(now_ms, notices) || current.is_some() {
            out.camera = self.player.camera();
        }
        out
    }

    /// 画面的前方和上方，主世界方向。没有附着空间时为 `None`。
    pub fn space_view(&self) -> Option<(Vec3, Vec3)> {
        let (_, turn) = self.dim.spaces.view?;
        let way = |d| Vec3::from(turn.apply(d).map(|v| v as f32));
        Some(self.tilted((way([0.0, 0.0, -1.0]), way([0.0, 1.0, 0.0]))))
    }

    /// 镜头在主世界里的位置和完整转动，含歪斜。没有附着空间时为 `None`，用普通镜头即可。
    ///
    /// 离开空间后还会歪一小会儿再扶正，所以在主世界里也要用它。
    pub fn space_camera(&self) -> Option<([f64; 3], mw_motion::Quat)> {
        self.dim.spaces.view
    }
}
