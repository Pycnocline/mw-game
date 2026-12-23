//! 仪表盘：坐着的这辆是哪一类，多快、离地多高，飞机该加速还是该抬头。
use super::Yard;
use crate::game::VoxelGame;
use mw_fleet::{Docked, Gauge, ENVELOPE, ROTOR, WHEEL, WING};
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 往下最多看多远找地面，格。
const DEEP: i32 = 128;
/// 离地不到这么高算还在地上，格。
const LOW: f32 = 1.0;
/// 隔多少帧重新看一次有哪些部件。
const AGAIN: u32 = 60;

/// 载具的种类，按装了什么部件分。同一套按键在各类上的作用不同。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Craft {
    /// 有轮子，跳跃键是刹车。
    Car,
    /// 什么都没有，在水上漂。
    #[default]
    Boat,
    /// 靠气囊或升力桨升降。
    Lifter,
    /// 有机翼。
    Plane,
}

/// 飞机还在地上时该做什么。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DashHint {
    /// 先加速，至少到每秒这么多格。
    Faster(f32),
    /// 够快了，抬头。
    PullUp,
}

/// 电动机缺电多久才提示，毫秒。刚按下油门时电还没分到，不算。
const WEAK_AFTER: u64 = 500;

/// 坐着时屏幕上显示的数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    /// 哪一类。
    pub craft: Craft,
    /// 每秒多少格。
    pub speed: f32,
    /// 最低处离地面或水面多少格；下面太深时没有。
    pub height: Option<f32>,
    /// 起飞前的提示，只有飞机有。
    pub hint: Option<DashHint>,
    /// 对接上了没有，电够不够。`power` 只在缺电有一会儿时才有。
    pub gauge: Gauge,
}

/// 对接和用电的读数。
#[derive(Default)]
pub(super) struct Meter {
    /// 单机此刻对上的口。
    pub docked: Docked,
    /// 联机时服务端说的状况。
    pub told: Option<Gauge>,
    now: Gauge,
    /// 从哪一刻起缺电，毫秒。
    weak: Option<u64>,
}

/// 上次看过的种类，不用每帧数一遍方块。
#[derive(Default)]
pub(super) struct Kind {
    key: Option<SpaceKey>,
    age: u32,
    craft: Craft,
}

impl Yard {
    /// 更新坐着的这辆的对接和用电状况。
    pub(super) fn read_gauge(&mut self, key: SpaceKey, now_ms: u64) {
        let m = &mut self.meter;
        let mut now = m.told.unwrap_or_else(|| self.fleet.gauge(key, &m.docked));
        m.weak = match now.power {
            Some(0..100) => m.weak.or(Some(now_ms)),
            _ => None,
        };
        let long = |since: u64| now_ms.saturating_sub(since) >= WEAK_AFTER;
        now.power = now.power.filter(|_| m.weak.is_some_and(long));
        m.now = now;
    }

    /// 记下坐着的这辆是哪一类。
    pub(super) fn know_craft(&mut self, spaces: &Spaces, key: SpaceKey) {
        self.craft.age += 1;
        if self.craft.key == Some(key) && self.craft.age < AGAIN {
            return;
        }
        let Some(space) = spaces.get(key) else { return };
        let cells = space.cells();
        let has = |name: &str| cells.iter().any(|(_, b)| self.catalog.is(*b, name));
        let craft = if has(WING) {
            Craft::Plane
        } else if has(ENVELOPE) || has(ROTOR) {
            Craft::Lifter
        } else if has(WHEEL) {
            Craft::Car
        } else {
            Craft::Boat
        };
        self.craft = Kind {
            key: Some(key),
            age: 0,
            craft,
        };
    }
}

impl VoxelGame {
    /// 坐在载具上时仪表盘显示什么。
    pub fn vehicle_dash(&self) -> Option<Dash> {
        let yard = self.dim.spaces.yard.as_ref()?;
        let key = yard.driving?;
        let pose = yard.fleet.shown(key)?;
        let craft = yard.craft.craft;
        let speed = pose.velocity.iter().map(|v| v * v).sum::<f64>().sqrt() as f32;
        let height = self.clearance(&pose, yard.fleet.bounds(key)?);
        let status = yard.fleet.status(key);
        let need = status.and_then(|s| s.takeoff);
        let grounded = craft == Craft::Plane && height.is_some_and(|h| h < LOW);
        let hint = need.filter(|_| grounded).map(|need| match speed >= need {
            true => DashHint::PullUp,
            false => DashHint::Faster(need),
        });
        Some(Dash {
            craft,
            speed,
            height,
            hint,
            gauge: yard.meter.now,
        })
    }

    /// 最低处离正下方的地面或水面多高。
    fn clearance(&self, pose: &Pose, (lo, hi): ([i32; 3], [i32; 3])) -> Option<f32> {
        let ends = |i: usize, far: bool| f64::from(if far { hi[i] + 1 } else { lo[i] });
        let corners = (0..8).map(|c| {
            let p = std::array::from_fn(|i| ends(i, c >> i & 1 == 1));
            pose.point_out(p)[1]
        });
        let low = corners.fold(f64::MAX, f64::min);
        let mid = pose.point_out(std::array::from_fn(|i| {
            (ends(i, false) + ends(i, true)) / 2.0
        }));
        let [x, _, z] = mid.map(|v| v.floor() as i32);
        // 轮子会陷进地面一点，从稍高处找起。
        let from = (low + 0.5).floor() as i32;
        let world = self.dim.streamer.world();
        let floor = (0..DEEP).map(|d| from - d).find(|&y| {
            let block = world.block(BlockPos::new(x, y, z));
            block.is_some_and(|b| self.registry.is_solid(b) || self.registry.is_liquid(b))
        })?;
        Some((low as f32 - (floor + 1) as f32).max(0.0))
    }
}
