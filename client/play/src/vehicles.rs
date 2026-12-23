//! 载具：放置、上下车、驾驶与收回。运动规则在 `mw-transport`，这里只接线。
//!
//! 小船与矿车是底座生物台账里的常驻个体，位姿即存档；速度只在内存里。
//! 乘坐不存档：读档后玩家站在原处，载具停在旁边。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use glam::{DVec3, Vec3};
use motion::{advance, cart_at, Motion, Rails};
use mw_items::ItemStack;
use mw_player::{FrameInput, VoxelView, WorldView};
use mw_runtime::{ActorPose, ActorSpec, Residency};
use mw_transport::{
    item_of, Boat, Mount, RailView, BOAT_HALF_WIDTH_MM, BOAT_HEIGHT_MM, CART_HALF_WIDTH_MM,
    CART_HEIGHT_MM, MOUNT_HALF_WIDTH_MM, MOUNT_HEIGHT_MM,
};
use std::collections::BTreeMap;

pub(crate) mod motion;
mod place;
pub use mw_transport::{
    BOAT_ITEM, BOAT_KIND, CART_ITEM, CART_KIND, MOUNT_HOST_KIND, MOUNT_KIND, SADDLE_ITEM,
};
pub(crate) use place::{place_spot, vehicle_use};

/// 画船用的方块贴图。
pub(crate) const BOAT_TILE: &str = "base:planks";
/// 画矿车用的方块贴图。
pub(crate) const CART_TILE: &str = "base:cobble";
pub(crate) const BOAT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: BOAT_HALF_WIDTH_MM,
    height_mm: BOAT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};
pub(crate) const CART_SPEC: ActorSpec = ActorSpec {
    half_width_mm: CART_HALF_WIDTH_MM,
    height_mm: CART_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 画坐骑用的方块贴图。
pub(crate) const MOUNT_TILE: &str = "base:dirt";
pub(crate) const MOUNT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: MOUNT_HALF_WIDTH_MM,
    height_mm: MOUNT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 乘坐时视点比脚底高多少。
const SEAT_EYE: f32 = 1.1;

#[derive(Default)]
pub(crate) struct Vehicles {
    pub(crate) riding: Option<u64>,
    /// 上一帧潜行键是否按着：按下的那一下才下车。
    pub(crate) sneak_down: bool,
    /// 上一帧后退键是否按着：停住的矿车按下的那一下才掉头。
    back_down: bool,
    /// 各载具的运动状态，按实体编号。
    motions: BTreeMap<u64, Motion>,
    /// 联机时刚下来的那辆停在哪，服务端的消息跟上之前照这个摆。
    pub(crate) parked: Option<crate::remote::parked::Parked>,
    /// 自己坐的载具这一帧的水平速度，下车时带着走。
    carried: Vec3,
}

/// 实体朝向（0 朝 +z）与玩家朝向（0 朝 -z）互换。
fn flip_yaw(yaw: f32) -> f32 {
    (std::f32::consts::PI - yaw).rem_euclid(std::f32::consts::TAU)
}

fn pose(m: &Motion) -> ActorPose {
    ActorPose {
        pos_mm: m.pos().to_array().map(|v| (v * 1000.0).round() as i32),
        // 速度留零：台账的被动推进不该再挪动载具。
        vel_mm_s: [0; 3],
        yaw_mdeg: (flip_yaw(m.yaw()).to_degrees() * 1000.0).round() as i32 % 360_000,
    }
}

impl VoxelGame {
    /// 正在乘坐的载具实体编号。
    pub fn riding(&self) -> Option<u64> {
        self.vehicles.riding
    }

    /// 在 `feet` 放一条船（`yaw` 按玩家朝向），返回实体编号。联机时返回 `None`。
    pub fn spawn_boat(&mut self, feet: impl Into<DVec3>, yaw: f32) -> Option<u64> {
        self.spawn_vehicle(BOAT_KIND, Motion::Boat(Boat::new(feet, yaw)))
    }

    /// 在 `cell` 这段铁轨上放一辆矿车；那里不是铁轨或在联机时返回 `None`。
    pub fn spawn_cart(&mut self, cell: glam::IVec3, yaw: f32) -> Option<u64> {
        let at = cell.as_dvec3() + DVec3::new(0.5, f64::from(mw_transport::RAIL_TOP), 0.5);
        let cart = cart_at(self, at, yaw)?;
        self.spawn_vehicle(CART_KIND, Motion::Cart(cart))
    }

    /// 在 `feet` 放一只上好鞍的坐骑（`yaw` 按玩家朝向）。联机时返回 `None`。
    pub fn spawn_mount(&mut self, feet: impl Into<DVec3>, yaw: f32) -> Option<u64> {
        self.spawn_vehicle(MOUNT_KIND, Motion::Mount(Mount::new(feet, yaw)))
    }

    fn spawn_vehicle(&mut self, kind: &str, m: Motion) -> Option<u64> {
        let id = self.spawn_actor_kind(kind, pose(&m).pos_mm, None)?;
        self.dim.actors.set_actor_next_turn_ms(id, u64::MAX);
        self.dim.actors.set_actor_pose(id, pose(&m));
        self.vehicles.motions.insert(id, m);
        Some(id)
    }

    /// 坐上 `id` 号载具。
    pub fn board(&mut self, id: u64) -> bool {
        if self.motion(id).is_none() {
            return false;
        }
        if self.remote_life.is_some() {
            self.vehicles.parked = None;
            self.push_remote_boat(crate::remote::boat::BOARD, id);
        }
        self.vehicles.riding = Some(id);
        self.vehicles.carried = Vec3::ZERO;
        // 上车那一下可能正按着潜行或后退，要松开再按才算。
        self.vehicles.sneak_down = true;
        self.vehicles.back_down = true;
        // 坐骑听缰绳：上去时转到骑手看的方向。
        let look = self.player.look.yaw;
        if let Some(Motion::Mount(m)) = self.vehicles.motions.get_mut(&id) {
            m.yaw = look;
        }
        if let Some(m) = self.motion(id) {
            self.player.teleport(m.seat());
            self.player.set_seat(Some((m.seat(), SEAT_EYE)));
        }
        true
    }

    /// 下车，站到旁边的干地上；四周没有落脚处就站在载具上方。
    pub fn dismount(&mut self) {
        let Some(id) = self.vehicles.riding.take() else {
            return;
        };
        self.player.set_seat(None);
        if self.remote_life.is_some() {
            self.push_remote_boat(crate::remote::boat::LEAVE, id);
        }
        let Some(m) = self.motion(id) else { return };
        self.park_remote(id, pose(&m));
        let (pos, yaw) = (m.pos(), m.yaw());
        let carried = std::mem::take(&mut self.vehicles.carried);
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let free = |p: DVec3| {
            let c = p.floor().as_ivec3();
            view.medium(c) == mw_player::Medium::Air
                && view.medium(c + glam::IVec3::Y) == mw_player::Medium::Air
                && view.medium(c - glam::IVec3::Y) == mw_player::Medium::Solid
        };
        let land = (0..8)
            .flat_map(|i| {
                let a = yaw + std::f32::consts::FRAC_PI_4 * i as f32;
                [1.3, 2.0].map(move |r| pos + Vec3::new(a.sin() * r, 0.0, -a.cos() * r).as_dvec3())
            })
            .flat_map(|p| [1.0, 0.0].map(|up| DVec3::new(p.x, (p.y + up).floor(), p.z)))
            .find(|&p| free(p));
        self.player.teleport(
            land.unwrap_or(pos + DVec3::Y * f64::from(BOAT_SPEC.height_mm as f32 / 1000.0)),
        );
        self.player.body.vel = carried;
    }

    /// 载具的当前状态：内存里没有就按台账位姿补一份静止的。脱轨的矿车没有状态。
    fn motion(&mut self, id: u64) -> Option<Motion> {
        let rec = self.actor_record(id)?;
        let kind = self.dim.actors.kind_name(rec.kind)?.to_owned();
        item_of(&kind)?;
        match self.vehicles.motions.get(&id) {
            // 脚下的铁轨没了就解除轨道约束，丢掉旧状态，按现在的位置重新找。
            Some(Motion::Cart(c)) if Rails(self).rail(c.cell).is_none() => {
                self.vehicles.motions.remove(&id);
            }
            Some(m) => return Some(*m),
            None => {}
        }
        let pos = DVec3::from(rec.pose.pos_mm.map(|v| f64::from(v) / 1000.0));
        let yaw = flip_yaw((rec.pose.yaw_mdeg as f32 / 1000.0).to_radians());
        let m = if kind == CART_KIND {
            Motion::Cart(cart_at(self, pos, yaw)?)
        } else if kind == MOUNT_KIND {
            Motion::Mount(Mount::new(pos, yaw))
        } else {
            Motion::Boat(Boat::new(pos, yaw))
        };
        self.vehicles.motions.insert(id, m);
        Some(m)
    }

    /// 每帧一次，在玩家移动之前：推进所有活跃的载具，乘坐时把移动输入交给它。
    pub(crate) fn ride(&mut self, mut input: FrameInput, dt: f32) -> FrameInput {
        // 被传送、重生或换维度挪走的人不再算在车上；死了也下车。
        if let Some(id) = self.vehicles.riding {
            let away = self
                .motion(id)
                .is_none_or(|m| m.pos().distance(self.player.body.pos) > 2.0);
            if away || self.life.dom.rec().is_dead() {
                self.vehicles.riding = None;
                self.player.set_seat(None);
            }
        }
        let sneak = input.movement.sneak;
        if self.vehicles.riding.is_some() && sneak && !self.vehicles.sneak_down {
            self.dismount();
            input.movement.sneak = false;
        }
        self.vehicles.sneak_down = sneak;
        let back = input.movement.forward < 0.0;
        let flip = back && !self.vehicles.back_down;
        self.vehicles.back_down = back;

        self.vehicles.parked = self.vehicles.parked.take().and_then(|p| p.wait(dt));
        // 联机时别人的载具由服务端推送，本机只推进自己坐的那辆。
        let ids: Vec<u64> = match self.remote_life {
            Some(_) => self.vehicles.riding.into_iter().collect(),
            None => self
                .dim
                .actors
                .active_iter()
                .filter(|r| {
                    self.dim
                        .actors
                        .kind_name(r.kind)
                        .is_some_and(|k| item_of(k).is_some())
                })
                .map(|r| r.id)
                .collect(),
        };
        self.vehicles.motions.retain(|id, _| ids.contains(id));
        for id in ids {
            let Some(mut m) = self.motion(id) else {
                continue;
            };
            let driven = self.vehicles.riding == Some(id);
            let before = m;
            advance(self, &mut m, driven.then_some(&input), driven && flip, dt);
            self.vehicles.motions.insert(id, m);
            if pose(&m) != pose(&before) {
                self.dim.actors.set_actor_pose(id, pose(&m));
            }
            if driven {
                if dt > 0.0 {
                    self.vehicles.carried = ((m.pos() - before.pos()).as_vec3() / dt).with_y(0.0);
                }
                self.player.set_seat(Some((m.seat(), SEAT_EYE)));
                input.movement = Default::default();
                input.sprint_pressed = false;
            }
        }
        input
    }

    /// 自己坐着的那辆画在哪：编号、位置和朝向。
    pub(crate) fn ridden_pose(&self) -> Option<(u64, [f32; 3], f32)> {
        let id = self.vehicles.riding?;
        let m = self.vehicles.motions.get(&id)?;
        Some((id, m.pos().as_vec3().to_array(), flip_yaw(m.yaw())))
    }

    /// 左键收回载具：回到背包（装不下就掉在脚边）。
    pub(crate) fn take_vehicle(&mut self, id: u64, survival: Option<&mut Survival<'_>>) {
        let Some(rec) = self.actor_record(id) else {
            return;
        };
        let Some(key) = self.dim.actors.kind_name(rec.kind).and_then(item_of) else {
            return;
        };
        self.dim.actors.remove_actor(id);
        self.vehicles.motions.remove(&id);
        // 取下鞍，牲畜还在原处。没装畜牧包时这个种类不存在，什么也不生成。
        if item_of(MOUNT_KIND) == Some(key) {
            self.spawn_actor_kind(MOUNT_HOST_KIND, rec.pose.pos_mm, None);
        }
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return;
        };
        let Some(item) = s.items.id(key) else {
            return;
        };
        if let Some(left) = s.inv.give(s.items, ItemStack::new(item, 1)) {
            let at = Vec3::from(rec.pose.pos_mm.map(|v| v as f32 / 1000.0)) + Vec3::Y * 0.5;
            self.drop_item(at.to_array(), left, s.items.max_stack(left.item), 0.5);
        }
    }
}
