//! 地面工程车：开到目标旁边的地面上挖填。比飞行机慢着走、快着干，够不着或开不到的格子留给飞行机。

use crate::plan::Task;
use crate::site::Site;
use glam::Vec3;
use mw_coord::{delta3, Coord};
use mw_pathfind::{route_astar, Cell, Graph};

/// 一个工程仓配的工程车数。
pub const TRUCKS: usize = 2;
/// 行驶速度，格每秒。
const SPEED: f32 = 6.;
/// 到位后施工一格的时间。
pub(crate) const DIG_MS: u32 = 100;
/// 水平伸臂。
const ARM: Coord = 3;
/// 相对车脚下能够到的高低范围。
const REACH_DOWN: Coord = 4;
const REACH_UP: Coord = 5;
/// 寻路只在起终点外扩这么多格的框里找。
const MARGIN: Coord = 12;
/// 起终点太远不开过去。
const MAX_DRIVE: Coord = 64;

#[derive(Clone, Debug, Default)]
pub(crate) struct Truck {
    /// 车脚下那一格；还没找到地面时为空。
    cell: Option<Cell>,
    /// 所属的工程仓，停下时记住。
    home: Cell,
    /// 相对工程仓那一格的位置。
    pub(crate) pos: Vec3,
    path: Vec<Cell>,
    pub(crate) task: Option<Task>,
    pub(crate) worked_ms: u32,
}

/// 地面上的通行图：一步走一格，最多上下一格。
struct Ground<'a> {
    site: &'a dyn Site,
    min: Cell,
    max: Cell,
}

impl Graph for Ground<'_> {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in [0, 1, -1] {
                out.push([c[0] + dx, c[1] + dy, c[2] + dz]);
            }
        }
    }

    fn service_ms(&self, c: Cell) -> Option<u32> {
        let inside = (0..3).all(|i| (self.min[i]..=self.max[i]).contains(&c[i]));
        (inside && self.site.standable(c)).then_some(100)
    }
}

/// 车停在一格里的位置，相对工程仓 `home`。
fn centre(home: Cell, c: Cell) -> Vec3 {
    Vec3::from_array(delta3(c, home).map(|v| v as f32)) + Vec3::new(0.5, 0., 0.5)
}

fn reaches(from: Cell, target: Cell) -> bool {
    let (dx, dy, dz) = (
        (target[0] - from[0]).abs(),
        target[1] - from[1],
        (target[2] - from[2]).abs(),
    );
    // 不碰自己脚下那一列。
    (dx, dz) != (0, 0) && dx.max(dz) <= ARM && (-REACH_DOWN..=REACH_UP).contains(&dy)
}

/// 一列里离 `y` 最近的可停车高度。
fn settle(site: &dyn Site, x: Coord, y: Coord, z: Coord) -> Option<Cell> {
    (0..=8)
        .flat_map(|d| [y - d, y + d])
        .map(|y| [x, y, z])
        .find(|&c| site.standable(c))
}

impl Truck {
    /// 在工程仓周围找个地方停下。
    pub(crate) fn park(&mut self, site: &dyn Site, home: Cell, taken: Option<Cell>) {
        if self.cell.is_some() {
            return;
        }
        let ring = (1..=3).flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r)]);
        self.cell = ring
            .filter_map(|(dx, dz)| settle(site, home[0] + dx, home[1], home[2] + dz))
            .find(|&c| Some(c) != taken);
        if let Some(c) = self.cell {
            self.home = home;
            self.pos = centre(self.home, c);
        }
    }

    pub(crate) fn cell(&self) -> Option<Cell> {
        self.cell
    }

    /// 能接这个任务就接下并定好路线。
    pub(crate) fn accept(&mut self, site: &dyn Site, task: Task) -> bool {
        let Some(now) = self.cell else {
            return false;
        };
        // 脚下被挖掉或埋住时先就近落脚。
        let Some(from) = settle(site, now[0], now[1], now[2]) else {
            self.cell = None;
            return false;
        };
        if from != now {
            self.cell = Some(from);
            self.pos = centre(self.home, from);
        }
        if reaches(from, task.pos) {
            self.task = Some(task);
            self.path.clear();
            return true;
        }
        let Some(path) = drive_to(site, from, task.pos) else {
            return false;
        };
        self.path = path;
        self.path.reverse();
        self.path.pop();
        self.task = Some(task);
        true
    }

    /// 走一步；到位且活干满时间时返回这格任务。
    pub(crate) fn step(&mut self, ms: u32) -> Option<Task> {
        let task = self.task?;
        if let Some(&next) = self.path.last() {
            let gap = centre(self.home, next) - self.pos;
            let drive = SPEED * ms as f32 / 1000.;
            self.worked_ms = 0;
            if gap.length() > drive {
                self.pos += gap.normalize() * drive;
            } else {
                self.pos = centre(self.home, next);
                self.cell = Some(next);
                self.path.pop();
            }
            return None;
        }
        self.worked_ms += ms;
        if self.worked_ms < DIG_MS {
            return None;
        }
        self.worked_ms = 0;
        self.task = None;
        Some(task)
    }
}

/// 开到一个够得着 `target` 的位置的路线，含起点。
fn drive_to(site: &dyn Site, from: Cell, target: Cell) -> Option<Vec<Cell>> {
    if (target[0] - from[0]).abs().max((target[2] - from[2]).abs()) > MAX_DRIVE {
        return None;
    }
    let spot = (1..=ARM)
        .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r)])
        .filter_map(|(dx, dz)| settle(site, target[0] + dx, target[1], target[2] + dz))
        .filter(|&c| reaches(c, target))
        .min_by_key(|c| (c[0] - from[0]).abs() + (c[2] - from[2]).abs())?;
    let low = |i: usize| from[i].min(spot[i]) - MARGIN;
    let high = |i: usize| from[i].max(spot[i]) + MARGIN;
    let ground = Ground {
        site,
        min: [low(0), low(1), low(2)],
        max: [high(0), high(1), high(2)],
    };
    route_astar(&ground, from, spot, 1, 100)
}
