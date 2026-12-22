//! 大气散射：给定太阳和月亮的方向，算出它们照到地面、照到云上的颜色，以及天空各方向的亮度。
//! 天空、地面、雾和云都从这里取光，颜色才会一致。纯计算，不依赖图形设备。
//!
//! 模型是球形大气里的瑞利、米氏散射和臭氧吸收，高次散射用“各向同性、随高度和太阳高度变化”
//! 的表近似（Hillaire 2020 的做法，独立按论文公式实现）。长度单位是千米。
use glam::Vec3;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// 地面与大气顶的半径。
pub const GROUND: f32 = 6360.;
pub const TOP: f32 = 6460.;
const RAYLEIGH: Vec3 = Vec3::new(5.802e-3, 13.558e-3, 33.1e-3);
/// 尘埃和水汽。总厚度约 0.03，相当于晴朗而不算特别通透的天；对蓝光挡得更多，落日才红。
const MIE: Vec3 = Vec3::new(20e-3, 25e-3, 32e-3);
const MIE_EXTINCTION: Vec3 = Vec3::new(21.5e-3, 26.8e-3, 34e-3);
const OZONE: Vec3 = Vec3::new(0.650e-3, 1.881e-3, 0.085e-3);
/// 米氏散射向前的程度。
pub const FORWARD: f32 = 0.76;
/// 地面的平均反光率，只影响高次散射和从下往上照的光。
pub const SOIL: f32 = 0.22;

/// 透射率表的尺寸：横向是视线朝上的程度，纵向是高度。
pub const CLEAR_SIZE: [usize; 2] = [128, 32];
/// 高次散射表的边长：横向是太阳朝上的程度，纵向是高度。
pub const SPREAD_SIZE: usize = 32;

/// 一处空气对光的作用，每千米。
struct Air {
    rayleigh: Vec3,
    mie: Vec3,
    extinction: Vec3,
}

fn air(height: f32) -> Air {
    let r = (-height / 8.).exp();
    let m = (-height / 1.2).exp();
    let o = (1. - (height - 25.).abs() / 15.).max(0.);
    Air {
        rayleigh: RAYLEIGH * r,
        mie: MIE * m,
        extinction: RAYLEIGH * r + MIE_EXTINCTION * m + OZONE * o,
    }
}

fn exp(v: Vec3) -> Vec3 {
    Vec3::new(v.x.exp(), v.y.exp(), v.z.exp())
}

/// 从半径 `r` 处朝上程度 `mu` 的方向走到大气顶的距离。
fn to_top(r: f32, mu: f32) -> f32 {
    (-r * mu + (r * r * (mu * mu - 1.) + TOP * TOP).max(0.).sqrt()).max(0.)
}

/// 走到地面的距离，碰不到地面时为空。
fn to_ground(r: f32, mu: f32) -> Option<f32> {
    let inside = r * r * (mu * mu - 1.) + GROUND * GROUND;
    (mu < 0. && inside >= 0.).then(|| (-r * mu - inside.sqrt()).max(0.))
}

fn rayleigh_phase(c: f32) -> f32 {
    3. / (16. * PI) * (1. + c * c)
}

fn mie_phase(c: f32) -> f32 {
    let g = FORWARD;
    let k = 3. / (8. * PI) * (1. - g * g) / (2. + g * g);
    k * (1. + c * c) / (1. + g * g - 2. * g * c).max(1e-4).powf(1.5)
}

/// 照亮大气的一个天体：指向它的单位向量，和它在大气外照到正对着的白面上的亮度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub dir: Vec3,
    pub light: Vec3,
}

/// 预先算好的两张表。
pub struct Atmosphere {
    /// 从某处朝某方向看出大气，还剩多少光。
    pub clear: Vec<Vec3>,
    /// 高次散射的亮度，除以天体的亮度。
    pub spread: Vec<Vec3>,
}

/// 透射率表的横坐标：地平线附近变化最快，按离地平线的角度开方分布。
fn clear_u(r: f32, mu: f32) -> f32 {
    let horizon = -(1. - (GROUND / r).powi(2)).max(0.).sqrt();
    ((mu - horizon) / (1. - horizon)).clamp(0., 1.).sqrt()
}

fn sample(table: &[Vec3], [w, h]: [usize; 2], u: f32, v: f32) -> Vec3 {
    let x = u.clamp(0., 1.) * (w - 1) as f32;
    let y = v.clamp(0., 1.) * (h - 1) as f32;
    let (i, j) = ((x as usize).min(w - 2), (y as usize).min(h - 2));
    let (fx, fy) = (x - i as f32, y - j as f32);
    let row = |j: usize| table[j * w + i].lerp(table[j * w + i + 1], fx);
    row(j).lerp(row(j + 1), fy)
}

impl Atmosphere {
    /// 全程序共用一份，第一次用时算。
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<Atmosphere> = OnceLock::new();
        SHARED.get_or_init(Self::bake)
    }

    fn bake() -> Self {
        let [w, h] = CLEAR_SIZE;
        let mut made = Self {
            clear: Vec::with_capacity(w * h),
            spread: Vec::new(),
        };
        for j in 0..h {
            let r = GROUND + (TOP - GROUND) * (j as f32 / (h - 1) as f32).powi(2);
            let horizon = -(1. - (GROUND / r).powi(2)).max(0.).sqrt();
            for i in 0..w {
                let u = i as f32 / (w - 1) as f32;
                let mu = horizon + (1. - horizon) * u * u;
                let step = to_top(r, mu) / 64.;
                let mut depth = Vec3::ZERO;
                for k in 0..64 {
                    let t = (k as f32 + 0.5) * step;
                    let at = (r * r + t * t + 2. * r * mu * t).sqrt();
                    depth += air(at - GROUND).extinction * step;
                }
                made.clear.push(exp(-depth));
            }
        }
        let n = SPREAD_SIZE;
        made.spread = (0..n * n)
            .map(|k| {
                let mu = (k % n) as f32 / (n - 1) as f32 * 2. - 1.;
                let r = GROUND + (TOP - GROUND) * ((k / n) as f32 / (n - 1) as f32).powi(2);
                made.bounce(r, mu)
            })
            .collect();
        made
    }

    /// 从半径 `r` 处看朝上程度 `mu` 的天体，光还剩多少；被地面挡住时为零。
    pub fn through(&self, r: f32, mu: f32) -> Vec3 {
        let horizon = -(1. - (GROUND / r).powi(2)).max(0.).sqrt();
        // 日月有大小，落到地平线时是慢慢消失的。
        let shown = ((mu - horizon) / 0.009 * 0.5 + 0.5).clamp(0., 1.);
        let v = ((r - GROUND) / (TOP - GROUND)).max(0.).sqrt();
        sample(&self.clear, CLEAR_SIZE, clear_u(r, mu), v) * shown
    }

    fn many(&self, r: f32, mu: f32) -> Vec3 {
        let v = ((r - GROUND) / (TOP - GROUND)).max(0.).sqrt();
        sample(&self.spread, [SPREAD_SIZE; 2], mu * 0.5 + 0.5, v)
    }

    /// 高次散射：先求二次散射的亮度和一次散射后仍留在空气里的比例，再按等比级数加到无穷次。
    fn bounce(&self, r: f32, sun_mu: f32) -> Vec3 {
        const RAYS: usize = 64;
        let sun = Vec3::new((1. - sun_mu * sun_mu).max(0.).sqrt(), sun_mu, 0.);
        let at = Vec3::new(0., r, 0.);
        let (mut second, mut kept) = (Vec3::ZERO, Vec3::ZERO);
        for dir in sphere(RAYS) {
            let ground = to_ground(r, dir.y);
            let step = ground.unwrap_or_else(|| to_top(r, dir.y)) / 20.;
            let mut clear = Vec3::ONE;
            for k in 0..20 {
                let p = at + dir * ((k as f32 + 0.5) * step);
                let pr = p.length();
                let a = air(pr - GROUND);
                let scatter = a.rayleigh + a.mie;
                let fade = exp(-a.extinction * step);
                let gain = clear * (Vec3::ONE - fade) / a.extinction.max(Vec3::splat(1e-7));
                second += gain * scatter * self.through(pr, sun.dot(p / pr)) / (4. * PI);
                kept += gain * scatter;
                clear *= fade;
            }
            if ground.is_some() {
                let up = (at + dir * (step * 20.)).normalize();
                let mu = sun.dot(up);
                second += clear * self.through(GROUND, mu) * mu.max(0.) * SOIL / PI;
            }
        }
        let (second, kept) = (second / RAYS as f32, kept / RAYS as f32);
        second / (Vec3::ONE - kept).max(Vec3::splat(1e-3))
    }

    /// 从离地 `height` 千米处朝 `dir` 看到的天空亮度，不含天体本身。
    /// 单位与 [`Body::light`] 相同：被它正对着照亮的白面。
    pub fn sky(&self, height: f32, dir: Vec3, bodies: &[Body], steps: usize) -> Vec3 {
        let at = Vec3::new(0., GROUND + height, 0.);
        let ground = to_ground(at.y, dir.y);
        let step = ground.unwrap_or_else(|| to_top(at.y, dir.y)) / steps as f32;
        let (mut sum, mut clear) = (Vec3::ZERO, Vec3::ONE);
        for k in 0..steps {
            let p = at + dir * ((k as f32 + 0.5) * step);
            let r = p.length();
            let a = air(r - GROUND);
            let fade = exp(-a.extinction * step);
            let gain = clear * (Vec3::ONE - fade) / a.extinction.max(Vec3::splat(1e-7));
            for body in bodies {
                let c = dir.dot(body.dir);
                let mu = body.dir.dot(p / r);
                let once = a.rayleigh * rayleigh_phase(c) + a.mie * mie_phase(c);
                let many = (a.rayleigh + a.mie) * self.many(r, mu);
                // 白面把照度除以 π 反射出来，这里乘回去。
                sum += gain * (once * self.through(r, mu) + many) * body.light * PI;
            }
            clear *= fade;
        }
        sum
    }
}

/// 球面上均匀分布的 `n` 个方向。
pub fn sphere(n: usize) -> impl Iterator<Item = Vec3> {
    (0..n).map(move |i| {
        let y = 1. - (2. * i as f32 + 1.) / n as f32;
        let a = i as f32 * TAU * 0.618_034;
        let r = (1. - y * y).sqrt();
        Vec3::new(a.cos() * r, y, a.sin() * r)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun(degrees: f32) -> [Body; 1] {
        let a = degrees.to_radians();
        [Body {
            dir: Vec3::new(a.cos(), a.sin(), 0.),
            light: Vec3::ONE,
        }]
    }

    #[test]
    fn noon_sky_is_blue_and_sunset_light_is_red() {
        let air = Atmosphere::shared();
        let up = air.sky(0.2, Vec3::Y, &sun(60.), 32);
        assert!(up.z > up.y && up.y > up.x, "{up}");
        let high = air.through(GROUND, 1.);
        let low = air.through(GROUND, 0.02);
        assert!(high.min_element() > 0.6, "{high}");
        assert!(low.x > 3. * low.y && low.y > 3. * low.z, "{low}");
    }

    #[test]
    fn sky_fades_smoothly_after_sunset() {
        let air = Atmosphere::shared();
        let mut last = f32::MAX;
        for step in 0..=40 {
            let c = air.sky(0.2, Vec3::Y, &sun(20. - step as f32), 32);
            assert!(c.is_finite() && c.min_element() >= 0., "{step} {c}");
            assert!(c.y < last && c.y > 0., "{step}");
            last = c.y;
        }
        assert!(last < 1e-3);
    }

    #[test]
    fn scattering_never_makes_light() {
        // 正午时整片天空加直射光照到地面的，不能多过大气外的；地面反光另加，留出余量。
        let air = Atmosphere::shared();
        let bodies = sun(90.);
        let n = 512;
        let sky: Vec3 = sphere(n)
            .filter(|d| d.y > 0.)
            .map(|d| air.sky(0., d, &bodies, 32) * d.y)
            .sum::<Vec3>()
            * (4. / n as f32);
        let total = sky + air.through(GROUND, 1.);
        assert!(total.max_element() < 1.1, "{total}");
        assert!(total.min_element() > 0.7, "{total}");
    }

    #[test]
    fn higher_places_see_the_sun_longer() {
        let air = Atmosphere::shared();
        let mu = (-1.5f32).to_radians().sin();
        assert_eq!(air.through(GROUND, mu), Vec3::ZERO);
        assert!(air.through(GROUND + 5., mu).x > 0.);
    }
}
