//! 哪里炸了、场摆在哪、镜头怎么震。只用内存，不碰显卡，也不写回游戏。
mod embers;
mod place;

use crate::feel::{self, Feel};
use crate::show::{Show, Source, Step, Work, BURSTS, FUSES, HOLES, SOURCES};
use crate::Dice;
use embers::Embers;
use glam::{IVec3, Vec3};
use place::Place;

/// 推演每秒走几步。帧率再高也不多算。
const RATE: f32 = 60.;
/// 一帧最多补几步，卡顿时宁可慢放。
pub const MOST_STEPS: u32 = 3;
/// 最后一次起爆之后，烟留这么多秒；之前几秒加快散掉。
const LINGER: f32 = 14.;
const THIN_FROM: f32 = 10.;

/// 一处爆炸。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    /// 世界坐标。
    pub at: Vec3,
    /// 这里同时起爆了几个。
    pub charges: f32,
}

/// 估计的整堆炸药，决定场摆在哪、多粗。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pile {
    /// 还没炸的那一堆的正中，世界坐标。
    pub middle: Vec3,
    /// 一共大约多少个。
    pub charges: f32,
}

#[derive(Clone, Copy, Debug)]
struct Burnt {
    at: Vec3,
    reach: f32,
    age: f32,
}

/// 爆炸画面的状态。
#[derive(Debug)]
pub struct Stage {
    /// 所有位置的参照点，烟散尽后才换。
    base: IVec3,
    place: Option<Place>,
    burnt: Vec<Burnt>,
    /// 刚炸开的洞：位置、半径、还当空的多久。
    holes: Vec<(Vec3, f32, f32)>,
    embers: Embers,
    work: Work,
    sources: Vec<Source>,
    dice: Dice,
    /// 上一次起爆之后过了多久。
    quiet: f32,
    owed: f32,
    time: f32,
    flash: f32,
    shake: f32,
    /// 连着炸时人会习惯，1 表示完全习惯。
    worn: f32,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            base: IVec3::ZERO,
            place: None,
            burnt: Vec::new(),
            holes: Vec::new(),
            embers: Embers::default(),
            work: Work::default(),
            sources: Vec::new(),
            dice: Dice::new(7),
            quiet: LINGER,
            owed: 0.,
            time: 0.,
            flash: 0.,
            shake: 0.,
            worn: 0.,
        }
    }
}

impl Stage {
    /// 这一帧新炸的几处。`ground` 只认扬得起尘的，没炸的炸药不算。
    pub fn explode(&mut self, blasts: &[Blast], pile: Pile, ground: &dyn Fn(IVec3) -> bool) {
        if blasts.is_empty() {
            return;
        }
        if self.place.is_none() && self.burnt.is_empty() {
            self.base = blasts[0].at.floor().as_ivec3();
            self.time = 0.;
        }
        let total: f32 = blasts.iter().map(|b| b.charges).sum();
        let pile = Pile {
            middle: pile.middle - self.base.as_vec3(),
            charges: pile.charges.max(total),
        };
        // 几处分一把火星，同时炸得再多也不多撒。
        let sparks = 46_usize.div_ceil(blasts.len()).max(3);
        for b in blasts {
            self.one(b, pile, sparks, ground);
        }
        self.quiet = 0.;
        let kick = total.cbrt();
        // 头一下最重；连着炸时只留一点低低的颤，不然晃眼。
        self.worn = (self.worn + 0.35 * kick).min(1.);
        let most = 0.6 - 0.52 * self.worn;
        self.shake = self.shake.max((self.shake + 0.22 * kick).min(most));
        self.flash = self.flash.max((0.5 + 0.12 * kick).min(1.));
    }

    fn one(&mut self, b: &Blast, pile: Pile, sparks: usize, solid: &dyn Fn(IVec3) -> bool) {
        let at = b.at - self.base.as_vec3();
        let big = b.charges.max(1.).cbrt();
        let reach = 4.6 * big;
        let moved = Place::fit(self.place, at, pile);
        if moved.fresh {
            self.sources.clear();
            self.work = Work {
                fresh: true,
                ..Work::default()
            };
        }
        if let Some(remap) = moved.remap {
            // 还没注入的跟着换单位。
            for s in &mut self.sources {
                for i in 0..3 {
                    s.at[i] = (s.at[i] - remap[i]) / remap[3];
                }
                s.at[3] /= remap[3];
            }
        }
        let place = moved.place;
        self.work.seed = true;
        self.place = Some(place.after(moved.remap));
        let feel = Feel::of(place.cell);
        let turn = self.dice.span(0., 40.);
        let r = (0.55 * big).max(0.9).max(1.8 * place.cell);
        // 球里按 1.2 减距离分，平均是 0.45。
        let volume = 0.45 * 4.189 * r.powi(3);
        let rate = feel.gas * b.charges / feel.burst / volume;
        self.sources.push(place.source(at, r, [1., rate, 0., turn]));
        let floor = b.at.floor().as_ivec3();
        let drop = (4. + 2. * place.cell) as i32;
        if let Some(k) = (0..=drop.max(5)).find(|k| solid(floor - IVec3::Y * *k)) {
            let ground = at - Vec3::Y * (k as f32 - 1.);
            let push = 31. * place.cell.sqrt();
            let dust = place.source(ground, reach * 1.5, [2., 1.1, push, turn]);
            self.sources.push(dust);
        }
        let extra = self.sources.len().saturating_sub(SOURCES);
        self.sources.drain(..extra);
        self.holes.push((at, 1.4 * big + 1., 0.5));
        let extra = self.holes.len().saturating_sub(HOLES);
        self.holes.drain(..extra);
        self.scorch(at, reach * 1.2);
        self.embers
            .burst(at, big, place.cell, sparks, &mut self.dice);
    }

    fn scorch(&mut self, at: Vec3, reach: f32) {
        let near = |b: &&mut Burnt| b.at.distance(at) < b.reach * 0.45;
        if let Some(b) = self.burnt.iter_mut().find(near) {
            b.age = b.age.min(0.4);
            b.reach = b.reach.max(reach);
            return;
        }
        if self.burnt.len() == BURSTS {
            self.burnt.remove(0);
        }
        self.burnt.push(Burnt { at, reach, age: 0. });
    }

    /// 往前走 `dt` 秒，给出这一帧要画的。`fuses` 是正在烧的引信：炸药的位置和烧到几成；
    /// `look` 是镜头朝向，风往画面里侧吹，烟不糊镜头。
    pub fn frame(
        &mut self,
        dt: f32,
        fuses: &[(IVec3, f32)],
        look: Vec3,
        solid: &dyn Fn(IVec3) -> bool,
    ) -> Show {
        self.quiet += dt;
        self.time += dt;
        self.burnt.iter_mut().for_each(|b| b.age += dt);
        self.burnt.retain(|b| b.age < LINGER);
        self.holes.iter_mut().for_each(|h| h.2 -= dt);
        self.holes.retain(|h| h.2 > 0.);
        if self.quiet >= LINGER {
            self.place = None;
        }
        let idle = self.place.is_none() && self.burnt.is_empty();
        if let Some((first, _)) = fuses.first().filter(|_| idle) {
            self.base = *first;
        }
        let base = self.base;
        self.embers.step(dt, &|p| solid(base + p));
        let mut show = Show {
            base,
            time: self.time,
            flash: self.flash,
            smoky: self.place.is_some(),
            bursts: self
                .burnt
                .iter()
                .map(|b| (b.at.extend(b.reach).to_array(), b.age))
                .collect(),
            fuses: fuses
                .iter()
                .take(FUSES)
                .map(|(p, k)| (*p - base).as_vec3().extend(*k).to_array())
                .collect(),
            sparks: self.embers.sparks(),
            ..Show::default()
        };
        self.embers
            .fuse_sparks(&show.fuses, self.time, &mut show.sparks);
        if let Some(place) = self.place {
            (show.corner, show.cell) = (place.corner.as_vec3(), place.cell);
            show.work = self.work(place, dt, look);
        }
        self.flash *= (-18. * dt).exp();
        self.shake *= (-3.6 * dt).exp();
        self.worn *= (-0.4 * dt).exp();
        show
    }

    fn work(&mut self, place: Place, dt: f32, look: Vec3) -> Work {
        self.owed = (self.owed + dt * RATE).min(MOST_STEPS as f32 + 0.99);
        let steps = self.owed.floor();
        self.owed -= steps;
        let feel = Feel::of(place.cell);
        let side = look.with_y(0.).normalize_or(Vec3::X);
        let wind = (side * 0.7 + side.cross(Vec3::Y)).normalize() * feel.wind;
        let hurry = 1.2 * ((self.quiet - THIN_FROM) / 2.).clamp(0., 1.);
        let mut holes = [[0.; 4]; HOLES];
        for (slot, (at, r, _)) in holes.iter_mut().zip(&self.holes) {
            *slot = (*at - place.corner.as_vec3()).extend(*r).to_array();
        }
        let sources = std::mem::take(&mut self.sources);
        let world = self.base + place.corner;
        let step = Step {
            corner: world.extend(self.holes.len() as i32).to_array(),
            main: [place.cell, 1. / RATE, sources.len() as f32, hurry],
            wind: wind.extend(feel.burst).to_array(),
            rates: [feel.cool, feel.fade, feel.rise, feel.thin],
            more: [feel.swirl, feel.drag, feel.jet, feel.cap],
            sun: [0., 1., 0., 0.],
            remap: place.remap,
            holes,
        };
        self.place = Some(place.settled());
        Work {
            step: Some(step),
            steps: steps as u32,
            sources,
            ..std::mem::take(&mut self.work)
        }
    }

    /// 镜头这一刻往右、往上偏多少弧度。
    pub fn sway(&self) -> [f32; 2] {
        let t = self.time;
        let wave = |f: f32, p: f32| (t * f + p).sin() + 0.5 * (t * f * 2.3 + p * 2.).sin();
        [wave(31., 0.), wave(27., 1.7)].map(|v| v * self.shake * 0.011)
    }

    /// 碎块该飞多快、多大，跟着场的粗细走。没在炸时是最细的格子。
    pub fn cell(&self) -> f32 {
        self.place.map_or(feel::FINEST, |p| p.cell)
    }
}

#[cfg(test)]
mod tests;
