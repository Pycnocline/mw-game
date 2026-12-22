//! 单机的载具：放船、上下船、划船与收船。运动规则在 `mw-transport`，这里只接线。
//!
//! 船是底座生物台账里的一种常驻个体（[`BOAT_KIND`]），位姿即存档；速度只在内存里。
//! 乘坐不存档：读档后玩家站在原处，船停在旁边。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use glam::Vec3;
use mw_items::ItemStack;
use mw_player::{FrameInput, Hit, VoxelView, WorldView};
use mw_runtime::{ActorPose, ActorSpec, Residency};
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_transport::{Boat, BoatDrive, BoatParams, BOAT_HALF_WIDTH_MM, BOAT_HEIGHT_MM, BOAT_SEAT_UP};
use std::collections::BTreeMap;

pub use mw_transport::{BOAT_ITEM, BOAT_KIND};
/// 画船用的方块贴图。
pub(crate) const BOAT_TILE: &str = "base:planks";
pub(crate) const BOAT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: BOAT_HALF_WIDTH_MM,
    height_mm: BOAT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 坐在船里时视点比脚底高多少。
const SEAT_EYE: f32 = 1.1;

#[derive(Default)]
pub(crate) struct Vehicles {
    pub(crate) riding: Option<u64>,
    /// 上一帧潜行键是否按着：按下的那一下才下船。
    pub(crate) sneak_down: bool,
    /// 各条船的运动状态，按实体编号。
    pub(crate) boats: BTreeMap<u64, Boat>,
}

/// 实体朝向（0 朝 +z）与玩家朝向（0 朝 -z）互换。
fn flip_yaw(yaw: f32) -> f32 {
    (std::f32::consts::PI - yaw).rem_euclid(std::f32::consts::TAU)
}

fn pose(b: &Boat) -> ActorPose {
    ActorPose {
        pos_mm: b.pos.to_array().map(|v| (v * 1000.0).round() as i32),
        // 速度留零：台账的被动推进不该再挪动船。
        vel_mm_s: [0; 3],
        yaw_mdeg: (flip_yaw(b.yaw).to_degrees() * 1000.0).round() as i32 % 360_000,
    }
}

fn seat(b: &Boat) -> Vec3 {
    b.pos + Vec3::Y * BOAT_SEAT_UP
}

impl VoxelGame {
    /// 正在乘坐的载具实体编号。
    pub fn riding(&self) -> Option<u64> {
        self.vehicles.riding
    }

    /// 在 `feet` 放一条船（`yaw` 按玩家朝向），返回实体编号。联机时返回 `None`。
    pub fn spawn_boat(&mut self, feet: Vec3, yaw: f32) -> Option<u64> {
        let boat = Boat::new(feet, yaw);
        let id = self.spawn_actor_kind(BOAT_KIND, pose(&boat).pos_mm, None)?;
        self.dim.actors.set_actor_next_turn_ms(id, u64::MAX);
        self.dim.actors.set_actor_pose(id, pose(&boat));
        self.vehicles.boats.insert(id, boat);
        Some(id)
    }

    /// 坐上 `id` 号船。
    pub fn board(&mut self, id: u64) -> bool {
        if self.boat(id).is_none() {
            return false;
        }
        if self.remote_life.is_some() {
            self.push_remote_boat(crate::remote::boat::BOARD, id);
        }
        self.vehicles.riding = Some(id);
        // 上船那一下可能正按着潜行，要松开再按才下船。
        self.vehicles.sneak_down = true;
        if let Some(b) = self.boat(id) {
            self.player.teleport(seat(&b));
            self.player.set_seat(Some((seat(&b), SEAT_EYE)));
        }
        true
    }

    /// 下船，站到旁边的干地上；四周没有落脚处就站在船上方。
    pub fn dismount(&mut self) {
        let Some(id) = self.vehicles.riding.take() else {
            return;
        };
        self.player.set_seat(None);
        if self.remote_life.is_some() {
            self.push_remote_boat(crate::remote::boat::LEAVE, id);
        }
        let Some(b) = self.boat(id) else { return };
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let free = |p: Vec3| {
            let c = p.floor().as_ivec3();
            view.medium(c) == mw_player::Medium::Air
                && view.medium(c + glam::IVec3::Y) == mw_player::Medium::Air
                && view.medium(c - glam::IVec3::Y) == mw_player::Medium::Solid
        };
        let land = (0..8)
            .flat_map(|i| {
                let a = b.yaw + std::f32::consts::FRAC_PI_4 * i as f32;
                [1.3, 2.0].map(move |r| b.pos + Vec3::new(a.sin() * r, 0.0, -a.cos() * r))
            })
            .flat_map(|p| [1.0, 0.0].map(|up| Vec3::new(p.x, (p.y + up).floor(), p.z)))
            .find(|&p| free(p));
        self.player
            .teleport(land.unwrap_or(b.pos + Vec3::Y * BOAT_SPEC.height_mm as f32 / 1000.0));
    }

    /// 船的当前状态：内存里没有就按台账位姿补一份静止的。
    pub(crate) fn boat(&mut self, id: u64) -> Option<Boat> {
        let rec = self.actor_record(id)?;
        if self.dim.actors.kind_name(rec.kind) != Some(BOAT_KIND) {
            return None;
        }
        Some(*self.vehicles.boats.entry(id).or_insert_with(|| {
            let pos = Vec3::from(rec.pose.pos_mm.map(|v| v as f32 / 1000.0));
            Boat::new(
                pos,
                flip_yaw((rec.pose.yaw_mdeg as f32 / 1000.0).to_radians()),
            )
        }))
    }

    /// 每帧一次，在玩家移动之前：推进所有活跃的船，乘坐时把移动输入交给船。
    pub(crate) fn ride(&mut self, mut input: FrameInput, dt: f32) -> FrameInput {
        // 被传送、重生或换维度挪走的人不再算在船上；死了也下船。
        if let Some(id) = self.vehicles.riding {
            let away = self
                .boat(id)
                .is_none_or(|b| b.pos.distance(self.player.body.pos) > 2.0);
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

        // 联机时别人的船由服务端推送，本机只推进自己坐的那条。
        let ids: Vec<u64> = match self.remote_life {
            Some(_) => self.vehicles.riding.into_iter().collect(),
            None => self
                .dim
                .actors
                .active_iter()
                .filter(|r| self.dim.actors.kind_name(r.kind) == Some(BOAT_KIND))
                .map(|r| r.id)
                .collect(),
        };
        self.vehicles.boats.retain(|id, _| ids.contains(id));
        let params = BoatParams::default();
        for id in ids {
            let Some(mut b) = self.boat(id) else { continue };
            let driven = self.vehicles.riding == Some(id);
            let drive = if driven {
                BoatDrive {
                    throttle: input.movement.forward,
                    turn: input.movement.right,
                }
            } else {
                BoatDrive::default()
            };
            let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
            let before = b;
            b.step(&view, &params, drive, dt);
            self.vehicles.boats.insert(id, b);
            if pose(&b) != pose(&before) {
                self.dim.actors.set_actor_pose(id, pose(&b));
            }
            if driven {
                self.player.set_seat(Some((seat(&b), SEAT_EYE)));
                input.movement = Default::default();
                input.sprint_pressed = false;
            }
        }
        input
    }

    /// 联机时自己坐的船按本机状态画，不等服务端回传。
    pub(crate) fn place_ridden_boat(&self, all: &mut [ActorRenderInstance]) {
        let Some(id) = self.vehicles.riding else {
            return;
        };
        let Some(b) = self.vehicles.boats.get(&id) else {
            return;
        };
        for a in all.iter_mut().filter(|a| a.id == id) {
            a.pos = b.pos.to_array();
            a.yaw = flip_yaw(b.yaw);
        }
    }

    /// 左键收船：船回到背包（装不下就掉在脚边）。
    pub(crate) fn take_boat(&mut self, id: u64, survival: Option<&mut Survival<'_>>) {
        let Some(b) = self.boat(id) else { return };
        self.dim.actors.remove_actor(id);
        self.vehicles.boats.remove(&id);
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return;
        };
        let Some(item) = s.items.id(BOAT_ITEM) else {
            return;
        };
        if let Some(left) = s.inv.give(s.items, ItemStack::new(item, 1)) {
            let at = b.pos + Vec3::Y * 0.5;
            self.drop_item(at.to_array(), left, s.items.max_stack(left.item), 0.5);
        }
    }
}

/// 本帧手持船右键：放到视线上的水面，或放在点中方块的顶面。
pub(crate) fn boat_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    if !input.use_pressed
        || out.opened.is_some()
        || out.chest.is_some()
        || out.bench
        || out.placed.is_some()
    {
        return;
    }
    let holding = survival
        .inv
        .held()
        .is_some_and(|h| survival.items.get(h.item).key == BOAT_ITEM);
    if !holding {
        return;
    }
    let Some(feet) = boat_spot(game, out.camera.eye, out.target) else {
        return;
    };
    let yaw = game.player().look.yaw;
    if game.spawn_boat(feet, yaw).is_none() || survival.mode == Mode::Creative {
        return;
    }
    let slot = survival.inv.selected;
    if let Some(held) = survival.inv.inv.get(slot) {
        let left = (held.count > 1).then(|| ItemStack {
            count: held.count - 1,
            ..held
        });
        survival.inv.inv.set(slot, left);
    }
}

/// 视线能放船的位置：水面上，或点中方块的顶面；船身占的地方要空着。
pub(crate) fn boat_spot(game: &VoxelGame, eye: Vec3, target: Option<Hit>) -> Option<Vec3> {
    let dir = game.player().look.direction().to_array();
    let water = crate::bucket_use::first_fluid(game, eye.to_array(), dir);
    let feet = match (water, target) {
        (Some((p, _)), _) => Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.75, p.z as f32 + 0.5),
        (None, Some(hit)) if hit.normal.y > 0 => {
            hit.adjacent().as_vec3() + Vec3::new(0.5, 0.0, 0.5)
        }
        _ => return None,
    };
    let shape = Boat::new(feet, 0.0).aabb(&BoatParams::default());
    let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
    (!mw_player::collide::any_solid(&view, &shape)).then_some(feet)
}
