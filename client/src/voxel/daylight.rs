//! 这一刻照亮世界的光：太阳、月亮、天空各来多少。全部由 [`super::atmosphere`] 算出，
//! 所以地面、云、雾和天空的颜色总是对得上。亮度的单位：正午太阳下的白色方块约为 1。
use super::atmosphere::{sphere, Atmosphere, Body, GROUND, SOIL};
use super::sky::SkyState;
use super::tint::{blush, enrich, gilded, luma, overcast_tint, richness};
use glam::Vec3;

/// 大气外的阳光。略偏暖，正午落到地面接近白色。
const SUN: Vec3 = Vec3::new(1.38, 1.27, 1.24);
/// 月光。真实的月光只有阳光的四十万分之一，这里按人眼适应后的感觉放大，并偏蓝。
const MOON: Vec3 = Vec3::new(0.0050, 0.0075, 0.0123);
/// 月光落到地上、照到云上，比散在空气里的再亮几倍：夜空要暗，岸边的石头要看得见。
const MOON_GROUND: f32 = 4.4;
const MOON_CLOUD: f32 = 1.2;
/// 没有日月时夜空自己的微光。
const NIGHT: Vec3 = Vec3::new(0.00026, 0.00042, 0.00078);
/// 看天空时离地多高，千米。
pub const EYE_HEIGHT: f32 = 0.2;
/// 云按这个高度取光，千米：比它实际画的位置高，日落后还能亮一会儿。
const CLOUD_HEIGHT: f32 = 2.;
/// 光线再斜也按这个高度投影，影子不会长到无穷远。
const LOWEST: f32 = 0.07;
/// 全阴时云缝里漏下来的直射光有多亮。周围都暗，眼睛看着比晴天的还亮，所以大于 1。
const THROUGH_CLOUD: f32 = 1.3;
/// 雷暴时的。
const THROUGH_STORM: f32 = 0.2;
/// 全阴时地面平均照到几成漏下来的光，其余被云影盖住。
const GAPS: f32 = 0.16;

/// 太阳或月亮。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    pub body: Body,
    /// 穿过大气落到地面、照在正对着的白面上的亮度，不计云。
    pub ground: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Daylight {
    pub sun: Shine,
    pub moon: Shine,
    /// 投下影子的那一个：方向已抬到能投影的高度，亮度是云影之外的地方的。
    pub main: Body,
    /// `main` 是太阳还是月亮。
    pub by_sun: bool,
    /// 照到云上的光，不计云自己的遮挡。
    pub cloud: Vec3,
    /// 天光落在朝各方向的白面上的亮度，球谐系数，按 1、y、z、x、xy、yz、3z²−1、xz、x²−y² 排列。
    pub sky: [Vec3; 9],
    /// 阴天的程度，0..1。
    pub overcast: f32,
    /// 天空、日光和云的颜色补浓几倍；太阳越低越浓，见 `tint.rs`。
    pub rich: f32,
    /// 天空、日光和云再乘上的颜色；平时是白，见 `tint.rs`。
    pub blush: Vec3,
}

impl Daylight {
    pub fn of(state: &SkyState) -> Self {
        let air = Atmosphere::shared();
        let dir = Vec3::from(state.sun_dir);
        let shine = |dir: Vec3, light: Vec3| Shine {
            ground: light * air.through(GROUND, dir.y),
            body: Body { dir, light },
        };
        let sun = shine(dir, SUN);
        // 月亮大致在太阳对面，偏开一些，免得总是满天正中。
        let mut moon = shine((-dir + Vec3::new(0., 0., 0.35)).normalize(), MOON);
        // 夜里的眼睛分不清颜色，低垂的月亮照出来的也是冷光，不发黄发绿。
        let cold = |c: Vec3, gain: f32| MOON * (gain * luma(c) / luma(MOON));
        moon.ground = cold(moon.ground, MOON_GROUND);
        let rich = richness(dir.y, state.mood.dust);
        let blush = blush(dir.y, state.mood.dust);
        let overcast = state.overcast.clamp(0., 1.);
        let thick = state.storm.clamp(0., 1.);
        let kept = THROUGH_CLOUD + (THROUGH_STORM - THROUGH_CLOUD) * thick;
        let open = 1. - (1. - kept) * overcast;
        let above = |s: &Shine| s.body.light * air.through(GROUND + CLOUD_HEIGHT, s.body.dir.y);
        // 比的是云那么高的地方：太阳先照到云，再照到地面。交接时两者都贴着地平线，
        // 地面上几乎没有直射光，看不出切换。
        let lead = if luma(above(&sun)) >= luma(above(&moon)) {
            sun
        } else {
            moon
        };
        let flat = Vec3::new(lead.body.dir.x, 0., lead.body.dir.z).normalize_or(Vec3::X);
        let rise = lead.body.dir.y.max(LOWEST);
        let main = Body {
            dir: flat * (1. - rise * rise).max(0.).sqrt() + Vec3::Y * rise,
            light: enrich(lead.ground, rich) * blush * open,
        };
        let falling = above(&lead);
        let falling = if lead == moon {
            cold(falling, MOON_CLOUD)
        } else {
            falling
        };
        let cloud = enrich(falling, rich) * blush;
        let bodies = [sun.body, moon.body];
        let fill = gilded(dir.y, state.mood.dust).lerp(Vec3::ONE, overcast);
        Self {
            sky: gather(air, &bodies, main, overcast, state.storm).map(|c| c * blush * fill),
            sun,
            moon,
            main,
            by_sun: lead != moon,
            cloud,
            overcast,
            rich,
            blush,
        }
    }

    pub fn bodies(&self) -> [Body; 2] {
        [self.sun.body, self.moon.body]
    }

    /// 夜空自己的微光。
    pub fn night() -> Vec3 {
        NIGHT
    }

    /// 天光落在朝 `n` 的白面上的亮度。着色器里有同一条公式。
    pub fn sky_on(&self, n: Vec3) -> Vec3 {
        let basis = basis(n);
        (0..9)
            .map(|k| self.sky[k] * basis[k])
            .sum::<Vec3>()
            .max(Vec3::ZERO)
    }

    /// 主光算上云影的平均亮度，给不看云影图的地方用。
    pub fn main_on_average(&self) -> Vec3 {
        self.main.light * (1. - (1. - GAPS) * self.overcast)
    }

    /// 主光相对正午的强弱，0..1。
    pub fn strength(&self) -> f32 {
        luma(self.main_on_average()).min(1.)
    }
}

fn basis(n: Vec3) -> [f32; 9] {
    [
        1.,
        n.y,
        n.z,
        n.x,
        n.x * n.y,
        n.y * n.z,
        3. * n.z * n.z - 1.,
        n.x * n.z,
        n.x * n.x - n.y * n.y,
    ]
}

/// 把整个天空（下半边是反光的地面）收成九个系数，并折算成朝各方向的白面看到的亮度。
fn gather(air: &Atmosphere, bodies: &[Body], main: Body, overcast: f32, storm: f32) -> [Vec3; 9] {
    const RAYS: usize = 128;
    let upper: Vec<(Vec3, Vec3)> = sphere(RAYS)
        .filter(|d| d.y > 0.)
        .map(|d| (d, air.sky(EYE_HEIGHT, d, bodies, 12) + NIGHT))
        .collect();
    let level = |list: &[(Vec3, Vec3)]| {
        list.iter().map(|(d, c)| *c * d.y).sum::<Vec3>() * (4. / RAYS as f32)
    };
    // 阴天时云把日月和天空的光搅匀，透下来一部分，四面八方一样灰。
    let direct: Vec3 = bodies
        .iter()
        .map(|b| b.light * air.through(GROUND, b.dir.y) * b.dir.y.max(0.))
        .sum();
    let whole = direct + level(&upper);
    let grey = Vec3::splat(luma(whole)).lerp(whole, 0.2)
        * overcast_tint(main.dir.y)
        * (0.24 - 0.12 * storm);
    let below = SOIL
        * (main.light * (1. - (1. - GAPS) * overcast) * main.dir.y
            + level(&upper).lerp(grey, overcast));
    // 各阶的归一系数，已乘上白面按余弦收光的折减（1、2/3、1/4）。
    const Y: [f32; 9] = [
        0.282_095, 0.488_603, 0.488_603, 0.488_603, 1.092_548, 1.092_548, 0.315_392, 1.092_548,
        0.546_274,
    ];
    let fold = |k: usize| match k {
        0 => 1.,
        1..=3 => 2. / 3.,
        _ => 0.25,
    };
    let mut sums = [Vec3::ZERO; 9];
    let mut add = |d: Vec3, c: Vec3| {
        for (k, b) in basis(d).into_iter().enumerate() {
            sums[k] += c * b * Y[k] * Y[k] * fold(k) * (4. * std::f32::consts::PI / RAYS as f32);
        }
    };
    for (d, c) in upper {
        // 云底比四周天边略亮。
        add(d, c.lerp(grey * (0.75 + 0.5 * d.y), overcast));
        add(-d, below);
    }
    sums
}

#[cfg(test)]
mod tests {
    use super::super::sky::DayCycle;
    use super::*;

    fn at(time: f32) -> Daylight {
        Daylight::of(&DayCycle::new(time).state())
    }

    #[test]
    fn noon_is_about_one_and_the_sky_fills_shadows_with_blue() {
        let noon = at(0.5);
        assert!((0.9..1.3).contains(&luma(noon.main.light)), "{noon:?}");
        let up = noon.sky_on(Vec3::Y);
        assert!(up.z > 1.5 * up.x, "{up}");
        assert!((0.05..0.35).contains(&luma(up)), "{up}");
        // 朝下的面只有地面反光。
        assert!(luma(noon.sky_on(-Vec3::Y)) > 0.05);
    }

    #[test]
    fn dusk_is_red_and_the_moon_takes_over_at_night() {
        let dusk = at(0.742);
        assert!(dusk.main.light.x > 2. * dusk.main.light.z, "{dusk:?}");
        assert!(dusk.main.dir.y >= LOWEST);
        let night = at(0.);
        assert!(night.main.dir.abs_diff_eq(night.moon.body.dir, 1e-5));
        assert!(night.main.light.z > night.main.light.x);
        assert!((0.005..0.05).contains(&luma(night.main.light)));
    }

    #[test]
    fn only_the_last_few_degrees_turn_the_sun_from_gold_to_red() {
        let green = |time: f32| {
            let light = at(time).cloud;
            light.y / light.x
        };
        assert_eq!(at(17.2 / 24.).blush, Vec3::ONE);
        assert_eq!(at(0.5).blush, Vec3::ONE);
        assert!(green(17.8 / 24.) < 0.6 * green(17.4 / 24.));
    }

    #[test]
    fn light_never_jumps_through_the_day() {
        let mut last = at(0.);
        for i in 1..=2000 {
            let now = at(i as f32 / 2000.);
            for (a, b) in [
                (last.main.light, now.main.light),
                (last.sky_on(Vec3::Y), now.sky_on(Vec3::Y)),
                (last.cloud, now.cloud),
            ] {
                assert!((a - b).abs().max_element() < 0.06, "{i}: {a} {b}");
            }
            // 换主光时两边都暗到看不见影子跳转。
            if last.main.dir.dot(now.main.dir) < 0.9 {
                assert!(luma(now.main.light) < 0.004, "{i}: {}", now.main.light);
            }
            last = now;
        }
    }

    #[test]
    fn clouds_hide_the_sun_but_not_all_light() {
        let mut state = DayCycle::new(0.45).state();
        let clear = Daylight::of(&state);
        state.overcast = 1.;
        let grey = Daylight::of(&state);
        assert!(luma(grey.main_on_average()) < 0.25 * luma(clear.main.light));
        // 云缝里照旧明亮，雷暴时连云缝也暗。
        assert!(luma(grey.main.light) > 0.5 * luma(clear.main.light));
        state.storm = 1.;
        let storm = Daylight::of(&state);
        assert!(luma(storm.main.light) < 0.3 * luma(clear.main.light));
        let up = grey.sky_on(Vec3::Y);
        assert!(luma(up) > 0.15, "{up}");
        // 阴天偏青蓝，但比晴天的蓝天灰得多。
        let blue = |c: Vec3| c.z / c.x - 1.;
        let open = clear.sky_on(Vec3::Y);
        assert!(blue(up) < 0.6 * blue(open), "{up} {open}");
    }

    #[test]
    fn even_light_from_everywhere_stays_even() {
        // 用均匀的灰云检查球谐折算：朝上朝侧差别不大。
        let mut state = DayCycle::new(0.5).state();
        state.overcast = 1.;
        let grey = Daylight::of(&state);
        let (up, side) = (luma(grey.sky_on(Vec3::Y)), luma(grey.sky_on(Vec3::X)));
        assert!(side > 0.35 * up && side < up, "{up} {side}");
    }
}
