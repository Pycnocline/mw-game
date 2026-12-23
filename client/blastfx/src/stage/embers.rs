//! 飞散的火星和引信头上的火花。
use crate::show::{Spark, SPARKS};
use crate::Dice;
use glam::{IVec3, Vec3};

#[derive(Clone, Copy, Debug)]
struct Ember {
    at: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    half: f32,
}

#[derive(Debug, Default)]
pub struct Embers(Vec<Ember>);

impl Embers {
    /// 起爆时溅出去 `many` 粒，格子粗的时候大一些、快一些。
    pub fn burst(&mut self, at: Vec3, big: f32, cell: f32, many: usize, dice: &mut Dice) {
        let grow = cell.max(0.5).sqrt() * 1.3;
        for _ in 0..many.min(SPARKS - self.0.len().min(SPARKS)) {
            let way = (dice.way() + Vec3::Y * 0.55).normalize_or_zero();
            self.0.push(Ember {
                at: at + way * 0.8 * big.min(6.),
                vel: way * dice.span(7., 21.) * grow,
                age: 0.,
                life: dice.span(0.4, 1.5) * grow,
                half: dice.span(0.035, 0.085) * (cell * 4.).sqrt(),
            });
        }
    }

    pub fn step(&mut self, dt: f32, solid: &dyn Fn(IVec3) -> bool) {
        for e in &mut self.0 {
            e.age += dt;
            e.vel.y -= 9. * dt;
            e.vel *= (-1.4 * dt).exp();
            e.at += e.vel * dt;
        }
        self.0
            .retain(|e| e.age < e.life && !solid(e.at.floor().as_ivec3()));
    }

    /// 从白热冷到暗红，最后缩没。
    pub fn sparks(&self) -> Vec<Spark> {
        let look = |e: &Ember| {
            let k = e.age / e.life;
            let color = match k {
                k if k < 0.3 => [1., 0.88, 0.5, 9.],
                k if k < 0.65 => [1., 0.58, 0.15, 5.],
                _ => [0.85, 0.26, 0.06, 2.5],
            };
            Spark {
                at: e.at.to_array(),
                half: e.half * (1. - k * 0.6),
                color,
            }
        };
        self.0.iter().map(look).collect()
    }

    /// 引信头上喷出来的小火花，每根十来粒，只看时间，不用记。
    pub fn fuse_sparks(&self, fuses: &[[f32; 4]], time: f32, out: &mut Vec<Spark>) {
        const EACH: u32 = 14;
        const LIFE: f32 = 0.35;
        for f in fuses {
            for j in 0..EACH {
                let clock = time / LIFE + j as f32 / EACH as f32;
                let age = clock.fract() * LIFE;
                let turn = (clock.floor() as u32).wrapping_mul(977);
                let mut dice = Dice::new(turn ^ (j * 131 + 5));
                let way = dice.way() * Vec3::new(1., 0.4, 1.) + Vec3::Y * 1.1;
                let fly = way.normalize_or_zero() * dice.span(1.5, 3.4) * age;
                let top = Vec3::new(f[0] + 0.5, f[1] + 1.04, f[2] + 0.5);
                out.push(Spark {
                    at: (top + fly - Vec3::Y * 5. * age * age).to_array(),
                    half: 0.03,
                    color: if age < LIFE * 0.5 {
                        [1., 0.9, 0.6, 10.]
                    } else {
                        [1., 0.55, 0.15, 5.]
                    },
                });
            }
        }
        out.truncate(SPARKS);
    }
}
