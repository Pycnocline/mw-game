//! 第一人称的手怎么动：切换、挥动、放置、吃东西、走路起伏和转头时的拖后。
//!
//! 只算视图空间（+X 右，+Y 上，-Z 前）里握点的摆放，不管手里是什么；
//! 同样的输入序列得到同样的结果，与帧率无关的部分都按秒推进。

use glam::{Mat4, Vec3};

/// 握点平时在视图里的位置。
const REST: Vec3 = Vec3::new(0.40, -0.30, -0.66);
/// 吃东西时握点移到嘴边。
const MOUTH: Vec3 = Vec3::new(0.08, -0.24, -0.50);
/// 收起、拿出各用多少秒。
const LOWER: f32 = 0.11;
const RAISE: f32 = 0.16;
/// 挥一下、放一下用多少秒。
const SWING: f32 = 0.28;
const PLACE: f32 = 0.22;
/// 收到最低处时握点往下多少。
const DOWN: f32 = 0.55;

/// 这一帧的输入。
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// 手里是什么；换一个值就是换了东西。
    pub key: u64,
    /// 左键按着（挖掘或攻击），挥完一下接着挥。
    pub attack: bool,
    /// 这一帧刚放下或用掉了东西。
    pub used: bool,
    /// 正在吃。
    pub eating: bool,
    /// 脚下的水平速度，格每秒；腾空时给 0。
    pub walking: f32,
    /// 视线的偏航和俯仰，弧度。
    pub look: [f32; 2],
    pub dt: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// 这一帧画哪样东西：收起旧东西的那一小段里还是旧的。
    pub key: u64,
    /// 握点的摆放：乘上东西自己的朝向就是视图空间里的模型矩阵。
    pub hand: Mat4,
}

#[derive(Clone, Debug, Default)]
pub struct HandMotion {
    started: bool,
    shown: u64,
    /// 1 是拿在手上，0 是收到画面外。
    raised: f32,
    swing: Option<f32>,
    place: Option<f32>,
    /// 0 平时，1 在嘴边。
    mouth: f32,
    chew: f32,
    stride: f32,
    bob: f32,
    look: [f32; 2],
    lag: [f32; 2],
}

impl HandMotion {
    pub fn step(&mut self, input: &Input) -> Pose {
        let dt = input.dt.clamp(0., 0.1);
        if !self.started {
            self.started = true;
            (self.shown, self.raised, self.look) = (input.key, 1., input.look);
        }
        if self.shown != input.key {
            self.raised -= dt / LOWER;
            if self.raised <= 0. {
                (self.shown, self.raised) = (input.key, 0.);
                (self.swing, self.place) = (None, None);
            }
        } else {
            self.raised = (self.raised + dt / RAISE).min(1.);
        }
        let eating = input.eating && self.shown == input.key;
        self.swing = advance(self.swing, dt / SWING, input.attack && !eating);
        self.place = advance(self.place, dt / PLACE, input.used);
        self.mouth = toward(self.mouth, f32::from(u8::from(eating)), dt / 0.18);
        self.chew = if self.mouth > 0. { self.chew + dt } else { 0. };

        let pace = (input.walking / 4.5).min(1.3);
        self.bob += (pace - self.bob) * (1. - (-8. * dt).exp());
        self.stride = (self.stride + input.walking * dt * 1.9) % std::f32::consts::TAU;

        // 转头时手慢半拍跟上。
        let turned = |a: f32, b: f32| {
            let pi = std::f32::consts::PI;
            (a - b + pi).rem_euclid(2. * pi) - pi
        };
        let keep = (-11. * dt).exp();
        for i in 0..2 {
            let delta = turned(input.look[i], self.look[i]);
            self.lag[i] = (self.lag[i] * keep + delta * 0.16).clamp(-0.07, 0.07);
        }
        self.look = input.look;
        Pose {
            key: self.shown,
            hand: self.matrix(),
        }
    }

    fn matrix(&self) -> Mat4 {
        let mut at = REST.lerp(MOUTH, smooth(self.mouth));
        at.x += self.stride.sin() * 0.022 * self.bob + self.lag[0];
        at.y += -self.stride.cos().abs() * 0.028 * self.bob - self.lag[1];
        at.y -= (1. - smooth(self.raised)) * DOWN;
        if self.mouth > 0. {
            at.y += (self.chew * 24.).sin() * 0.022 * self.mouth;
        }
        let mut pitch = -self.mouth * 0.25;
        let mut yaw = self.mouth * 0.35;
        if let Some(t) = self.swing {
            // 先快后慢地劈下去再收回。
            let s = (t.sqrt() * std::f32::consts::PI).sin();
            at += Vec3::new(
                -0.20 * s,
                0.07 * (t * std::f32::consts::TAU).sin(),
                -0.10 * s,
            );
            pitch -= 0.95 * s;
            yaw += 0.45 * s;
        }
        if let Some(t) = self.place {
            let s = (t * std::f32::consts::PI).sin();
            at += Vec3::new(-0.08 * s, -0.04 * s, -0.14 * s);
            pitch -= 0.3 * s;
        }
        Mat4::from_translation(at) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_x(pitch)
    }
}

/// 一次性动作的进度：走完就停，还要接着做就从头来。
fn advance(now: Option<f32>, step: f32, again: bool) -> Option<f32> {
    match now {
        Some(t) if t + step < 1. => Some(t + step),
        _ => again.then_some(0.),
    }
}

fn toward(v: f32, goal: f32, step: f32) -> f32 {
    v + (goal - v).clamp(-step, step)
}

fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut HandMotion, input: Input, frames: u32) -> Pose {
        let mut pose = m.step(&input);
        for _ in 1..frames {
            pose = m.step(&input);
        }
        pose
    }

    fn at(p: &Pose) -> Vec3 {
        p.hand.w_axis.truncate()
    }

    fn input(key: u64) -> Input {
        Input {
            key,
            dt: 1. / 60.,
            ..Input::default()
        }
    }

    #[test]
    fn switching_lowers_the_old_thing_before_raising_the_new() {
        let mut m = HandMotion::default();
        assert!(at(&run(&mut m, input(1), 2)).abs_diff_eq(REST, 1e-5));
        let early = m.step(&input(2));
        assert_eq!(early.key, 1);
        assert!(at(&early).y < REST.y);
        let mid = run(&mut m, input(2), 8);
        assert_eq!(mid.key, 2);
        assert!(at(&run(&mut m, input(2), 20)).abs_diff_eq(REST, 1e-5));
    }

    #[test]
    fn a_swing_ends_back_at_rest_and_repeats_while_held() {
        let mut m = HandMotion::default();
        let held = Input {
            attack: true,
            ..input(1)
        };
        assert!(!at(&run(&mut m, held, 6)).abs_diff_eq(REST, 0.02));
        assert!(!at(&run(&mut m, held, 40)).abs_diff_eq(REST, 0.02));
        assert!(at(&run(&mut m, input(1), 30)).abs_diff_eq(REST, 1e-5));
    }

    #[test]
    fn eating_brings_the_food_to_the_mouth() {
        let mut m = HandMotion::default();
        let eating = Input {
            eating: true,
            ..input(3)
        };
        let p = at(&run(&mut m, eating, 30));
        assert!(p.distance(MOUTH) < 0.03, "{p}");
    }
}
