//! 操作杆、螺旋桨、翼面、陀螺仪和加热器。
use crate::body::Frame;
use crate::cell::{Cell3, Part, DIRS};
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::tune::Tune;
use rapier3d::prelude::Vector;

/// 驾驶输入，每项在 -1 到 1 之间。没人驾驶时用默认值，等于拉着手刹。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// 前进为正，后退为负。
    pub throttle: f32,
    /// 右转为正。
    pub steer: f32,
    /// 上升为正。飞艇调温度，竖直螺旋桨调推力，飞机抬头。
    pub lift: f32,
    /// 刹车。
    pub brake: bool,
    /// 有没有人在开。
    pub manned: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            throttle: 0.0,
            steer: 0.0,
            lift: 0.0,
            brake: true,
            manned: false,
        }
    }
}

impl Controls {
    pub(crate) fn clean(self) -> Self {
        let f = |v: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            throttle: f(self.throttle),
            steer: f(self.steer),
            lift: f(self.lift),
            ..self
        }
    }

    pub(crate) fn idle(&self) -> bool {
        self.throttle == 0.0 && self.steer == 0.0 && self.lift == 0.0
    }
}

/// 升力系数最大到多少。
const MOST_LIFT: f32 = 3.4;

#[derive(Clone, Copy, Debug)]
struct Foil {
    at: Vector,
    normal: Vector,
    /// 随俯仰、转向偏多少。
    pitch: f32,
    yaw: f32,
}

/// 从格子里整理出来的动力部件。
#[derive(Clone, Debug, Default)]
pub(crate) struct Works {
    pub engines: usize,
    /// 电动机所在的格子。
    pub motors: Vec<Cell3>,
    props: Vec<(Vector, Vector)>,
    foils: Vec<Foil>,
    /// 没有车轮：左右两边的桨可以一快一慢来转向。
    twin: bool,
    center: Vector,
    burners: usize,
    gyros: usize,
    wings: usize,
}

impl Works {
    pub fn read(grid: &Grid, center: Vector) -> Self {
        let mut w = Self::default();
        let Some((lo, hi)) = grid.bounds() else {
            return w;
        };
        w.center = center;
        w.twin = !grid.iter().any(|(_, c)| c.part == Part::Wheel);
        let half = ((hi[2] - lo[2] + 1) as f32 * 0.5).max(1.0);
        for (c, cell) in grid.iter() {
            let at = point(mid(c));
            // 正值在质心后面。
            let aft = (at.z - center.z) / half;
            match cell.part {
                Part::Engine => w.engines += 1,
                Part::Motor => w.motors.push(c),
                Part::Burner => w.burners += 1,
                Part::Gyro => w.gyros += 1,
                Part::Propeller(d) => {
                    let d = DIRS[usize::from(d).min(5)];
                    w.props
                        .push((at, Vector::new(d[0] as f32, d[1] as f32, d[2] as f32)));
                }
                Part::Wing => {
                    w.wings += 1;
                    w.foils.push(Foil {
                        at,
                        normal: Vector::Y,
                        pitch: if aft > 0.45 { -1.0 } else { 0.0 },
                        yaw: 0.0,
                    });
                }
                Part::Fin => w.foils.push(Foil {
                    at,
                    normal: Vector::X,
                    pitch: 0.0,
                    yaw: if aft >= 0.0 { 1.0 } else { -1.0 },
                }),
                Part::Block | Part::Wheel | Part::Envelope => {}
            }
        }
        w
    }

    /// 发动机和通了电的电动机合起来的推力。`current` 是电动机一共分到几台的电。
    fn push(&self, current: f32, tune: &Tune) -> f32 {
        let live = current.clamp(0.0, self.motors.len() as f32);
        self.engines as f32 * tune.engine_push + live * tune.motor_push
    }

    /// 电动机此刻要出几成力，0 到 1。升降桨不论有没有人开都在托着机身。
    pub fn effort(&self, c: &Controls) -> f32 {
        if self.motors.is_empty() {
            return 0.0;
        }
        let lifts = self.props.iter().any(|(_, d)| d.y != 0.0);
        let turns = self.twin && !self.props.is_empty();
        if lifts {
            1.0
        } else if !c.manned {
            0.0
        } else if turns {
            c.throttle.abs().max(c.steer.abs())
        } else {
            c.throttle.abs()
        }
    }

    /// 有动力可用时，车轮能分到的份额：有水平螺旋桨时只剩滑行。
    pub fn wheel_push(&self, current: f32, tune: &Tune) -> f32 {
        let level = self.props.iter().any(|(_, d)| d.y == 0.0);
        if level {
            0.0
        } else {
            self.push(current, tune)
        }
    }

    pub fn flies(&self) -> bool {
        self.wings > 0
    }

    /// 抬着头至少要多快才离得了地；没有机翼的没有这个数。
    pub fn takeoff_speed(&self, mass: f32, tune: &Tune) -> Option<f32> {
        let push = tune.air * self.wings as f32 * MOST_LIFT;
        // 留一成余量，真飞时迎角到不了最好。
        (push > 0.0).then(|| (2.0 * mass * tune.gravity / push).sqrt() * 1.1)
    }

    /// 加热器把气室调到多热：松开按键就停在当前高度。
    pub fn heat(&self, f: &Frame, weight: f32, full: f32, c: &Controls) -> f32 {
        if self.burners == 0 || full <= 0.0 {
            return 0.0;
        }
        let want = c.lift * 5.0;
        (weight / full * (1.0 + 0.09 * (want - f.velocity.y))).clamp(0.0, 1.0)
    }

    pub fn apply(
        &self,
        f: &mut Frame,
        (c, current): (&Controls, f32),
        (mass, dt): (f32, f32),
        tune: &Tune,
    ) {
        let share = self.push(current, tune) / self.props.len().max(1) as f32;
        // 没有发动机就没有推力，也没有吹过舵面的尾流。
        let stream = 16.7 * (share / tune.engine_push).min(1.0);
        let mut wash = 0.0f32;
        for &(at, dir) in &self.props {
            let (p, d) = (f.out(at), f.turn(dir));
            let wet = f.wet(p);
            let flow = f.velocity_at(p).dot(d);
            let level = if dir.y != 0.0 {
                // 竖直桨：按住升降改推力，松开时大致托住自重。
                let hover = mass * tune.gravity / (share * self.props.len() as f32).max(1.0);
                hover * (1.0 + 0.25 * (c.lift * 5.0 - f.velocity.y))
            } else {
                let x = at.x - self.center.x;
                let split = if self.twin && x.abs() > 0.6 {
                    -c.steer * x.signum()
                } else {
                    0.0
                };
                -(c.throttle + split) * dir.z + c.steer * dir.x
            };
            if !c.manned && dir.y == 0.0 {
                continue;
            }
            let level = level.clamp(-1.0, 1.0);
            // 桨在水里转得慢，推力大。
            let top = tune.propeller_speed * (1.0 - 0.6 * wet);
            let fade = (1.0 - flow * level.signum() / top).clamp(0.0, 1.2);
            f.push_at(d * (share * level * fade), p);
            if dir.y == 0.0 {
                wash = wash.max(level.abs() * stream * fade.min(1.0));
            }
        }
        let fwd = f.turn(Vector::new(0.0, 0.0, -1.0));
        let crew = dt * self.foils.len() as f32;
        for foil in &self.foils {
            let p = f.out(foil.at);
            let n = f.turn(foil.normal);
            let v = f.velocity_at(p);
            let along = v.dot(fwd);
            let q2 = along * along + if foil.yaw != 0.0 { wash * wash } else { 0.0 };
            if q2 < 0.25 {
                continue;
            }
            let base = if foil.normal.y > 0.0 && foil.pitch == 0.0 {
                0.1
            } else {
                0.0
            };
            let bend = foil.pitch * c.lift * 0.5 - foil.yaw * c.steer * 0.9;
            let attack = (-v.dot(n)).atan2(q2.sqrt()) + base;
            // 迎角过大就慢慢失速，升力掉下来。
            let hold = (1.0 - (attack.abs() - 0.38).max(0.0) * 2.0).max(0.35);
            let lift = (9.0 * attack * hold + 3.0 * bend).clamp(-MOST_LIFT, MOST_LIFT);
            let rho = tune.air + (tune.water - tune.air) * f.wet(p);
            let q = 0.5 * rho * q2 * along.signum().max(if wash > 0.0 { 1.0 } else { -1.0 });
            // 升力垂直于来流而不是翼面，抬头时才不会变成刹车。
            let stream = v.normalize_or_zero();
            let across = if along.abs() > 3.0 {
                (n - stream * n.dot(stream)).normalize_or_zero()
            } else {
                n
            };
            // 一步之内最多抵消掉来流，否则又轻翼又多的东西在水里会越抖越快。
            let push = if bend == 0.0 && base == 0.0 {
                0.0
            } else {
                0.3 * along.abs().max(wash)
            };
            let most = f.heft(p, across) * (v.dot(n).abs() * 0.6 + push) / crew;
            f.push_at(across * (q * lift).clamp(-most, most), p);
            let slow = f.heft(p, fwd) * along.abs() / crew;
            f.push_at(fwd * (-q * lift * lift * 0.04).clamp(-slow, slow), p);
        }
        self.balance(f, c, (mass, dt), tune);
    }

    /// 陀螺仪：把机身扶平；飞机转向时让它往里侧倾。
    fn balance(&self, f: &mut Frame, c: &Controls, (mass, dt): (f32, f32), tune: &Tune) {
        if self.gyros == 0 {
            return;
        }
        let limit = self.gyros as f32 * tune.gyro;
        let fast = self.flies() && f.velocity.length() > 9.0;
        let (right, fwd) = (f.turn(Vector::X), f.turn(Vector::new(0.0, 0.0, -1.0)));
        let flat = Vector::new(right.x, 0.0, right.z).normalize_or_zero();
        let mut want = Vector::Y;
        if fast {
            let ahead = Vector::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
            want = (Vector::Y + flat * (c.steer * 0.5)
                - ahead * (c.lift * 0.32 + c.steer.abs() * 0.12))
                .normalize();
        }
        let up = f.turn(Vector::Y);
        // 又小又轻的东西一步就能转过头，力道按它好不好转来限。
        let k = (mass * 45.0).min(0.8 / (dt * f.nimble()));
        let mut t = up.cross(want) * k - f.spin * (k * 0.6);
        if fast {
            // 侧倾时顺势转弯。
            t.y += (-c.steer * 0.35 - f.spin.y) * k * 0.5;
        }
        f.torque += t.clamp_length_max(limit);
    }
}
