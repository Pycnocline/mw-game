//! 矿车：沿铁轨一格一格走。轨道形状不存状态，走到哪格就看四周有没有铁轨。
//!
//! 一格里的路线是“进口边中点 → 格心 → 出口边中点”，长度按 1 格算。相邻铁轨可以高一格
//! 或低一格（上下坡）。没有下一段铁轨就停在出口边上；未加载区块读不到铁轨，同样停住。

use crate::GRAVITY;
use glam::Vec3;
use mw_coord::delta;
use mw_player::CellVec;

/// 铁轨只读视图。
pub trait RailView {
    /// 这一格是铁轨时返回它的种类。
    fn rail(&self, cell: CellVec) -> Option<Rail>;
}

/// 铁轨种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rail {
    /// 普通铁轨。
    Plain,
    /// 加速铁轨。
    Booster,
}

/// 水平走向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    /// -z。
    North,
    /// +x。
    East,
    /// +z。
    South,
    /// -x。
    West,
}

impl Heading {
    /// 单位位移。
    pub fn step(self) -> CellVec {
        match self {
            Self::North => CellVec::NEG_Z,
            Self::East => CellVec::X,
            Self::South => CellVec::Z,
            Self::West => CellVec::NEG_X,
        }
    }

    /// 顺时针转 `quarters` 个直角。
    pub fn turned(self, quarters: u8) -> Self {
        const ALL: [Heading; 4] = [Heading::North, Heading::East, Heading::South, Heading::West];
        ALL[(self as usize + usize::from(quarters)) % 4]
    }

    /// 最接近视角朝向（`yaw = 0` 朝 -z）的走向。
    pub fn from_yaw(yaw: f32) -> Self {
        let q = (yaw / std::f32::consts::FRAC_PI_2).round() as i32;
        Self::North.turned(q.rem_euclid(4) as u8)
    }
}

/// 矿车手感参数，单位 格、秒。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CartParams {
    /// 手推能达到的速度。
    pub push_speed: f32,
    /// 手推加速度。
    pub push_accel: f32,
    /// 最高速度。
    pub max_speed: f32,
    /// 加速铁轨的加速度。
    pub boost_accel: f32,
    /// 滚动阻力。
    pub friction: f32,
    /// 刹车减速度。
    pub brake: f32,
    /// 上下坡的加速度。
    pub slope_accel: f32,
}

impl Default for CartParams {
    fn default() -> Self {
        Self {
            push_speed: 4.0,
            push_accel: 3.0,
            max_speed: 12.0,
            boost_accel: 12.0,
            // 轨道约束下的滚动阻力、刹车和坡道分量都按重力的比例给。
            friction: 0.015 * GRAVITY,
            brake: 0.4 * GRAVITY,
            slope_accel: 0.2 * GRAVITY,
        }
    }
}

/// 一次驾驶输入。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CartDrive {
    /// 正为推车，负为刹车。
    pub throttle: f32,
    /// 停住时掉头。由宿主只在按下刹车键的那一帧置位。
    pub flip: bool,
    /// 岔路口的选择：正为右，负为左。
    pub turn: f32,
}

/// 铁轨面在所在格里的高度。
pub const RAIL_TOP: f32 = 0.125;

/// 单次调用最多补算的时间。
const MAX_FRAME: f32 = 0.25;
const MAX_STEP: f32 = 1.0 / 60.0;

/// 一辆矿车的运动状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cart {
    /// 所在铁轨格。
    pub cell: CellVec,
    /// 从哪一边进来（指向进口的走向）。
    pub from: Heading,
    /// 朝哪一边出去。
    pub to: Heading,
    /// 出口相对本格的高度差：-1、0、1。
    pub rise: i32,
    /// 在本格路线上的进度，0..=1。
    pub t: f32,
    /// 沿路线的速度，恒非负。
    pub speed: f32,
}

impl Cart {
    /// 放在 `cell` 这段铁轨上，车头尽量朝 `heading`。那里不是铁轨时返回 `None`。
    pub fn new<R: RailView + ?Sized>(rails: &R, cell: CellVec, heading: Heading) -> Option<Self> {
        rails.rail(cell)?;
        let linked = |h: Heading| neighbor(rails, cell, h).is_some();
        let to = [0, 1, 3, 2]
            .map(|q| heading.turned(q))
            .into_iter()
            .find(|&h| linked(h))
            .unwrap_or(heading);
        let from = [2, 1, 3]
            .map(|q| to.turned(q))
            .into_iter()
            .find(|&h| linked(h))
            .unwrap_or(to.turned(2));
        Some(Self {
            cell,
            from,
            to,
            rise: neighbor(rails, cell, to).map_or(0, |c| delta(c.y, cell.y)),
            t: 0.5,
            speed: 0.0,
        })
    }

    /// 车底中心。
    pub fn pos(&self) -> Vec3 {
        let center = self.cell.as_vec3() + Vec3::new(0.5, RAIL_TOP, 0.5);
        if self.t < 0.5 {
            center + self.from.step().as_vec3() * (0.5 - self.t)
        } else {
            let along = self.t - 0.5;
            center + self.to.step().as_vec3() * along + Vec3::Y * self.rise as f32 * along * 2.0
        }
    }

    /// 车头朝向，按视角约定（`yaw = 0` 朝 -z）。
    pub fn yaw(&self) -> f32 {
        let d = if self.t < 0.5 {
            -self.from.step()
        } else {
            self.to.step()
        };
        (d.x as f32)
            .atan2(-d.z as f32)
            .rem_euclid(std::f32::consts::TAU)
    }

    /// 掉头。
    pub fn reverse(&mut self) {
        // 过了格心掉头时进出口互换，上下坡按原样走回格内。
        std::mem::swap(&mut self.from, &mut self.to);
        self.t = 1.0 - self.t;
        self.rise = 0;
    }

    /// 推进 `dt` 秒。脚下的铁轨没了就停住不动。
    pub fn step<R: RailView + ?Sized>(
        &mut self,
        rails: &R,
        p: &CartParams,
        drive: CartDrive,
        dt: f32,
    ) {
        if drive.flip && self.speed == 0.0 {
            self.reverse();
        }
        let mut left = dt.clamp(0.0, MAX_FRAME);
        while left > 0.0 {
            let h = left.min(MAX_STEP);
            self.substep(rails, p, drive, h);
            left -= h;
        }
    }

    fn substep<R: RailView + ?Sized>(&mut self, rails: &R, p: &CartParams, d: CartDrive, dt: f32) {
        let Some(rail) = rails.rail(self.cell) else {
            self.speed = 0.0;
            return;
        };
        let mut v = self.speed;
        if d.throttle > 0.0 && v < p.push_speed {
            v = (v + p.push_accel * d.throttle.min(1.0) * dt).min(p.push_speed);
        }
        if d.throttle < 0.0 {
            v -= p.brake * dt;
        }
        // 停在加速铁轨上也会起步。
        if rail == Rail::Booster && d.throttle >= 0.0 {
            v += p.boost_accel * dt;
        }
        let slope = if self.t >= 0.5 { self.rise } else { 0 };
        v -= slope as f32 * p.slope_accel * dt;
        v -= p.friction * dt;
        self.speed = v.clamp(0.0, p.max_speed);

        let mut t = self.t + self.speed * dt;
        // 过格心时按当下的铁轨重新选出口。
        if self.t < 0.5 && t >= 0.5 {
            self.choose_exit(rails, d.turn);
        }
        if t >= 1.0 {
            match neighbor(rails, self.cell, self.to) {
                Some(next) => {
                    t -= 1.0;
                    self.cell = next;
                    self.from = self.to.turned(2);
                    self.rise = 0;
                }
                None => {
                    t = 1.0;
                    self.speed = 0.0;
                }
            }
        }
        self.t = t;
    }

    /// 直行优先；岔路按驾驶者的左右，只有一边能走就走那边。
    fn choose_exit<R: RailView + ?Sized>(&mut self, rails: &R, turn: f32) {
        let ahead = self.from.turned(2);
        let (right, left) = (ahead.turned(1), ahead.turned(3));
        let order = if turn > 0.0 {
            [right, ahead, left]
        } else if turn < 0.0 {
            [left, ahead, right]
        } else {
            [ahead, right, left]
        };
        let found = order
            .into_iter()
            .find_map(|h| neighbor(rails, self.cell, h).map(|c| (h, delta(c.y, self.cell.y))));
        (self.to, self.rise) = found.unwrap_or((ahead, 0));
    }
}

/// 朝 `h` 的下一段铁轨：同层优先，其次高一格、低一格。
fn neighbor<R: RailView + ?Sized>(rails: &R, cell: CellVec, h: Heading) -> Option<CellVec> {
    [0, 1, -1]
        .into_iter()
        .map(|dy| cell + h.step() + CellVec::Y * dy)
        .find(|&c| rails.rail(c).is_some())
}
