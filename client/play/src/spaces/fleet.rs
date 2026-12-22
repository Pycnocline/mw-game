//! 载具的接线：右键核心出发，坐上去开，停稳后放回世界。规则在 `mw-fleet`。
//! 联机时物理在服务端，见 `online`。
mod aboard;
mod cargo;
mod debris;
mod drive;
mod kits;
mod lean;
mod online;
mod online_edit;
mod outside;
mod pieces;
pub(crate) mod preset;
mod sight;

pub(super) use cargo::Opened;
pub use online::DeckPose;
pub(super) use outside::hide;
pub(crate) use sight::DeckFeet;

use super::SpaceHost;
use crate::game::VoxelGame;
use glam::Vec3;
use mw_fleet::{Catalog, Controls, Fleet, Heading, Tune, PROPELLER, ROTOR, WHEEL};
use mw_motion::Pose;
use mw_player::WorldView;
use mw_scene::voxel::rig::craft::Pieces;
use mw_space_store::{SpaceKey, Spaces};
use mw_space_walk::Rider;
use mw_world::{fluid, BlockId, BlockPos, BlockRegistry, Registry, WorldEvent};
use mw_worldgen::Palette;
use std::sync::OnceLock;

/// 坐着时视点比核心顶面高多少。
const SEAT_EYE: f32 = 1.2;
/// 离座位远过这么多格，就当是被传送走了。
const AWAY: f32 = 4.0;

/// 一个维度的车队，以及玩家在开哪辆。
pub(super) struct Yard {
    pub fleet: Fleet,
    pub catalog: Catalog,
    cargo: cargo::Cargo,
    /// 会转的部件，连同朝向变体。它们单独画。
    pub hidden: Vec<BlockId>,
    blades: pieces::Blades,
    look: OnceLock<Pieces>,
    driving: Option<SpaceKey>,
    online: online::Online,
    outside: outside::Outside,
    lean: lean::Lean,
    /// 上一帧潜行键是否按着：按下的那一下才下车。
    sneak_down: bool,
    /// 上一帧车头的朝向，车转弯时视角跟着转。
    yaw: f32,
}

impl Yard {
    /// 地形方块排在方块表最前面，它们和矿石都不会被带走。
    pub fn open(registry: &Registry) -> Result<Self, String> {
        let mut terrain = Registry::new();
        Palette::register(&mut terrain)?;
        let terrain_end = terrain.len() as u32;
        let natural = |id: BlockId| {
            let ore = |name: &str| name.starts_with("base:ore_");
            id.0 < terrain_end || registry.def(id).is_some_and(|d| ore(&d.name))
        };
        Ok(Self {
            fleet: Fleet::new(Tune::default()),
            catalog: Catalog::read(registry, registry.len(), natural),
            cargo: cargo::Cargo::read(registry),
            hidden: turning(registry),
            blades: Default::default(),
            look: OnceLock::new(),
            driving: None,
            online: Default::default(),
            outside: Default::default(),
            lean: Default::default(),
            sneak_down: false,
            yaw: 0.0,
        })
    }

    /// 认领读出来的载具，返回读不懂的。
    pub fn restore(&mut self, spaces: &Spaces) -> Vec<SpaceKey> {
        self.fleet.restore(spaces, &self.catalog)
    }

    /// 这种方块能不能带着里面的东西离开主世界，载具和大环上都一样。
    pub fn carries(&self, block: BlockId) -> bool {
        self.cargo.takes(block)
    }

    /// 能不能在载具上放这种方块。
    pub fn takes(&self, registry: &dyn BlockRegistry, block: BlockId) -> bool {
        self.catalog.cell(block).is_some()
            && (self.cargo.takes(block) || registry.def(block).is_some_and(|d| !d.usable))
    }

    fn seat(&self, key: SpaceKey) -> Option<(Vec3, f32)> {
        let core = self.fleet.core(key)?;
        let pose = self.fleet.shown(key)?;
        Some((over(&pose, core, 1.0), self.ahead(key, &pose)))
    }

    /// 车头朝向，按玩家视角的算法：0 朝 -z，向右为正。
    fn ahead(&self, key: SpaceKey, pose: &Pose) -> f32 {
        let way = match self.fleet.heading(key).unwrap_or_default() {
            Heading::North => [0.0, 0.0, -1.0],
            Heading::East => [1.0, 0.0, 0.0],
            Heading::South => [0.0, 0.0, 1.0],
            Heading::West => [-1.0, 0.0, 0.0],
        };
        let [x, _, z] = pose.way_out(way);
        (x as f32).atan2(-z as f32)
    }
}

fn turning(registry: &Registry) -> Vec<BlockId> {
    [WHEEL, PROPELLER, ROTOR]
        .into_iter()
        .filter_map(|n| registry.lookup(n))
        .flat_map(|id| {
            let turns = registry.state(id).map_or(1, |s| s.kind.variants());
            (0..turns).map(move |i| registry.variant(id, i).unwrap_or(id))
        })
        .collect()
}

/// 某一格底面正中往上 `up` 格，在世界的哪里。
fn over(pose: &Pose, p: BlockPos, up: f64) -> Vec3 {
    let mid = [
        f64::from(p.x) + 0.5,
        f64::from(p.y) + up,
        f64::from(p.z) + 0.5,
    ];
    Vec3::from(pose.point_out(mid).map(|v| v as f32))
}

/// 停车和清理残骸时可以盖掉的方块：空气、水和花草。
fn free(registry: &dyn BlockRegistry, id: BlockId) -> bool {
    fluid::replaceable(registry, id) || registry.is_liquid(id)
}

impl SpaceHost {
    /// 主世界的方块变化告诉车队，车轮下面的地形才会更新。
    pub(crate) fn on_world_events(&mut self, events: &[WorldEvent]) {
        let Some(yard) = self.yard.as_mut().filter(|y| !y.fleet.is_empty()) else {
            return;
        };
        for e in events {
            if let WorldEvent::BlockChanged { pos, .. } = e {
                yard.fleet.ground_changed(*pos);
            }
        }
    }

    fn step_out(&mut self) {
        self.rider = Rider::default();
        self.stash = None;
    }
}

impl VoxelGame {
    /// 正在开的载具。
    pub fn driving(&self) -> Option<SpaceKey> {
        self.dim.spaces.yard.as_ref()?.driving
    }

    /// 全部载具的编号。
    pub fn vehicles(&self) -> Vec<SpaceKey> {
        let yard = self.dim.spaces.yard.as_ref();
        yard.map_or_else(Vec::new, |y| y.fleet.keys().collect())
    }

    /// 载具这一帧画在哪。
    pub fn vehicle_pose(&self, key: SpaceKey) -> Option<Pose> {
        self.dim.spaces.yard.as_ref()?.fleet.shown(key)
    }

    /// 把和 `core` 相连的方块变成载具，车头朝放核心时看的方向，并坐上去。
    pub fn launch_vehicle(&mut self, core: BlockPos) -> Result<SpaceKey, String> {
        if self.remote_life.is_some() {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        }
        let registry = self.registry.clone();
        let guards = self.dim.simulation.state().base.chests.guards.clone();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        };
        let block = self.dim.streamer.world().block_or_air(core);
        let heading = yard.catalog.ahead(block);
        // 其余能右键打开的方块多半要后台运转，还不会跟着走。
        let holds = |_: BlockPos, b: BlockId| {
            registry.def(b).is_some_and(|d| d.usable)
                && !yard.catalog.is_core(b)
                && !yard.cargo.takes(b)
        };
        guards.carrying(true);
        let lifted = yard
            .fleet
            .launch(
                self.dim.streamer.world_mut(),
                &mut self.dim.spaces.spaces,
                &yard.catalog,
                (core, heading),
                &holds,
            )
            .map_err(|e| e.to_string());
        guards.carrying(false);
        let (key, moved) = lifted?;
        self.move_cargo(&moved);
        self.drive_vehicle(key);
        Ok(key)
    }

    /// 坐上一辆载具的驾驶位。
    pub fn drive_vehicle(&mut self, key: SpaceKey) -> bool {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return false;
        };
        let Some((feet, yaw)) = yard.seat(key) else {
            return false;
        };
        yard.driving = Some(key);
        yard.sneak_down = true;
        yard.yaw = yaw;
        self.dim.spaces.step_out();
        self.player.set_seat(Some((feet, SEAT_EYE)));
        true
    }

    /// 离开驾驶位，站到核心旁边的甲板上；没有落脚处就站在核心上面。
    pub fn leave_vehicle(&mut self) {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        let Some(key) = yard.driving.take() else {
            return;
        };
        self.player.set_seat(None);
        yard.fleet.control(key, Controls::default());
        self.tell_left(key);
        let Some(yard) = self.dim.spaces.yard.as_ref() else {
            return;
        };
        let (Some(core), Some(pose)) = (yard.fleet.core(key), yard.fleet.shown(key)) else {
            return;
        };
        let feet = self.dim.spaces.spaces.get(key).and_then(|space| {
            let open = |p: BlockPos| !self.registry.is_solid(space.get(p));
            let spots = [[1, 0], [-1, 0], [0, 1], [0, -1]]
                .into_iter()
                .flat_map(|[x, z]| [0, 1].map(|y| core.offset([x, y, z])));
            spots
                .into_iter()
                .find(|p| open(*p) && open(p.offset([0, 1, 0])) && !open(p.offset([0, -1, 0])))
        });
        let (cell, up) = feet.map_or((core, 1.02), |p| (p, 0.02));
        self.stand_aboard(key, pose, cell, up);
    }

    /// 把停稳的载具放回世界。
    pub fn park_vehicle(&mut self, key: SpaceKey) -> Result<BlockPos, String> {
        let registry = self.registry.clone();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        };
        let world = self.dim.streamer.world_mut();
        let spaces = &mut self.dim.spaces.spaces;
        let parked = yard
            .fleet
            .park(world, spaces, &yard.catalog, key, &|b| free(&*registry, b))
            .map_err(|e| e.to_string())?;
        self.move_cargo(&parked.moved);
        self.lift_out();
        Ok(parked.core)
    }

    /// 载具摆正时方块可能盖住站在上面的人，往上让到空处。
    fn lift_out(&mut self) {
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let shape = self.player.body.aabb(&self.player.cfg);
        let up = (0..12).map(|i| i as f32 * 0.25);
        let clear =
            |up: &f32| !mw_player::collide::any_solid(&view, &shape.translated(Vec3::Y * *up));
        if let Some(up) = up.into_iter().find(clear).filter(|up| *up > 0.0) {
            let feet = self.player.body.pos + Vec3::Y * up;
            self.dim.spaces.step_out();
            self.player.teleport(feet);
        }
    }
}
