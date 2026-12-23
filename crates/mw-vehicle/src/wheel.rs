//! 车轮：几条射线拼出轮子的圆弧，弹簧托住车身，轮胎给抓地力。
use crate::body::Frame;
use crate::cell::{Cell3, Part};
use crate::drive::Controls;
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::tune::Tune;
use rapier3d::prelude::{Ray, RigidBodyHandle, Vector};

/// 画面要用的车轮状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// 在载具哪一格。
    pub cell: Cell3,
    /// 轮心比格心低多少。
    pub droop: f32,
    /// 转向角，弧度，右转为正。
    pub steer: f32,
    /// 滚过的角度，弧度。
    pub roll: f32,
    /// 是否着地。
    pub ground: bool,
    /// 轮胎正在打滑的速度，画灰尘和胎痕用。
    pub slip: f32,
    /// 拉住手刹时轮胎咬住的地点。
    pub(crate) grab: Option<Vector>,
}

impl Wheel {
    /// 从存档字段重建车轮状态（不携带求解器内部句柄或临时抓地锚点）。
    #[must_use]
    pub const fn restored(
        cell: Cell3,
        droop: f32,
        steer: f32,
        roll: f32,
        ground: bool,
        slip: f32,
    ) -> Self {
        Self {
            cell,
            droop,
            steer,
            roll,
            ground,
            slip,
            grab: None,
        }
    }
}

/// 射线碰到的地面。
pub(crate) struct Touch {
    pub far: f32,
    pub normal: Vector,
    /// 那一点的速度。
    pub velocity: Vector,
    /// 压在别的载具上时是哪一辆，有多重。
    pub body: Option<(RigidBodyHandle, f32)>,
}

/// 轮子压在别的载具上，那辆要受的反作用力。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    pub body: RigidBodyHandle,
    pub force: Vector,
    pub at: Vector,
}

const RAYS: i32 = 4;

pub(crate) fn read(grid: &Grid, old: &[Wheel], travel: f32) -> Vec<Wheel> {
    grid.iter()
        .filter(|(_, c)| c.part == Part::Wheel)
        .map(|(cell, _)| {
            old.iter()
                .find(|w| w.cell == cell)
                .copied()
                .unwrap_or(Wheel {
                    cell,
                    droop: travel,
                    steer: 0.0,
                    roll: 0.0,
                    ground: false,
                    slip: 0.0,
                    grab: None,
                })
        })
        .collect()
}

/// 推进所有车轮，返回压在别的载具上的力。
pub(crate) fn apply(
    wheels: &mut [Wheel],
    f: &mut Frame,
    c: &Controls,
    (mass, push, dt): (f32, f32, f32),
    tune: &Tune,
    cast: impl Fn(Ray, f32) -> Option<Touch>,
) -> Vec<Press> {
    let mut presses = Vec::new();
    let count = wheels.len() as f32;
    let share = mass / count.max(1.0);
    let up = f.turn(Vector::Y);
    let r = tune.wheel_radius;
    // 静止时压下行程的四成。
    let spring = share * tune.gravity / (tune.travel * 0.4);
    let damp = 2.0 * 0.45 * (spring * share).sqrt();
    let speed = f.velocity.dot(f.turn(Vector::new(0.0, 0.0, -1.0)));
    let middle = wheels.iter().map(|w| w.cell[2] as f32).sum::<f32>() / count.max(1.0);
    for w in wheels {
        let hub = point(mid(w.cell));
        let ahead = middle - w.cell[2] as f32;
        let turn = if ahead > 0.4 {
            // 越快能打的方向越小，免得一拐就翻。
            c.steer * 0.6 / (1.0 + speed.abs() * 0.07)
        } else {
            0.0
        };
        w.steer += (turn - w.steer).clamp(-3.0 * dt, 3.0 * dt);
        let (s, k) = w.steer.sin_cos();
        let fwd = f.turn(Vector::new(s, 0.0, -k));
        let at = f.out(hub);
        let mut best: Option<(f32, Touch)> = None;
        for i in -RAYS..=RAYS {
            let x = r * 0.96 * i as f32 / RAYS as f32;
            let drop = (r * r - x * x).sqrt();
            let ray = Ray::new(at + fwd * x + up * 0.5, -up);
            let Some(t) = cast(ray, 0.5 + tune.travel + drop) else {
                continue;
            };
            // 射线起点就在墙里：那是撞墙，由车身碰撞处理。
            if t.far <= 0.0 || t.normal.dot(up) < 0.2 {
                continue;
            }
            let droop = t.far - 0.5 - drop;
            if best.as_ref().is_none_or(|b| droop < b.0) {
                best = Some((droop, t));
            }
        }
        let Some((droop, touch)) = best else {
            w.ground = false;
            w.grab = None;
            w.slip = 0.0;
            w.droop += (tune.travel - w.droop) * (dt * 12.0).min(1.0);
            w.roll += (if c.manned { c.throttle * 14.0 } else { 0.0 }) * dt;
            continue;
        };
        let foot = at - up * (droop + r);
        let n = touch.normal;
        let v = f.velocity_at(foot) - touch.velocity;
        // 底下也会被带着动：两边一起变，抵消得太猛就会来回抖，按两边的轻重减小。
        let ease = touch.body.map_or(1.0, |(_, m)| m / (m + mass));
        let squash = tune.travel - droop;
        let load =
            (spring * squash - damp * ease * v.dot(up)).clamp(0.0, share * tune.gravity * 5.0);
        f.push_at(up * load, at);
        let side = fwd.cross(n).normalize_or_zero();
        let ahead = n.cross(side);
        let (vf, vs) = (v.dot(ahead), v.dot(side));
        let top = tune.wheel_speed;
        let braking = c.brake || (c.manned && c.throttle * vf < -0.5);
        // 抓地力往轮心抬一点，急转弯会侧倾但不容易翻。
        let hold = foot + up * (r * 0.6);
        // 重物堆得高时，同样的力在脚下带来的速度变化大好几倍；不按这个减小，一步就推过头，在原地一直抖。
        let calm = |d: Vector| ease * (2.0 * f.heft(hold, d) / mass).min(1.0);
        let (calm_f, calm_s) = (calm(ahead), calm(side));
        let drive = if braking {
            -vf * share / dt * 0.5 * calm_f
        } else {
            let fade = (1.0 - vf * c.throttle.signum() / top).clamp(0.0, 1.0);
            push / count * c.throttle * fade - vf * share * 0.03
        };
        let mut grip = ahead * drive - side * (vs * share / dt * 0.5 * calm_s);
        // 停住以后咬住一个地点，坡上才不会慢慢往下溜。
        let parked = c.brake && touch.body.is_none() && v.length() < 0.6;
        w.grab = parked.then(|| w.grab.unwrap_or(foot));
        if let Some(g) = w.grab {
            let off = foot - g;
            let pull =
                |d: Vector, calm: f32| -d * (share * calm * (off.dot(d) * 400.0 + v.dot(d) * 28.0));
            grip = pull(ahead, calm_f) + pull(side, calm_s);
        }
        let limit = tune.grip * load;
        let ask = grip.length();
        w.slip = if ask > limit { v.length() } else { 0.0 };
        if ask > limit {
            grip *= limit / ask;
            w.grab = None;
        }
        f.push_at(grip, hold);
        if let Some((body, _)) = touch.body {
            presses.push(Press {
                body,
                force: -(up * load + grip),
                at: foot,
            });
        }
        w.ground = true;
        w.droop = droop.clamp(-0.45, tune.travel);
        w.roll += vf / r * dt;
    }
    presses
}
