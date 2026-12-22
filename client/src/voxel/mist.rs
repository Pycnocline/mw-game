//! 空气里的雾有多浓。清晨和雨天浓，正午薄；贴着水面和谷底最浓，往上很快散开。纯计算。
use super::sky::SkyState;
use glam::Vec3;

/// 雾最浓的高度：海面，也是河谷和低地的高度。
const FLOOR: f32 = 63.;

/// 每走一格，光被挡掉多少，由两部分相加。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mist {
    /// 到处都有的一层，决定远山发淡的程度。
    pub even: f32,
    /// 低处的雾，在 [`Self::floor`] 及以下最浓。
    pub low: f32,
    pub floor: f32,
    /// 低处的雾每往上这么多格，浓度降到 1/e。
    pub depth: f32,
    /// 清晨和雨天厚厚的一层霾，漫过山腰，天边也罩得住。
    pub haze: f32,
    /// 霾每往上这么多格，浓度降到 1/e。
    pub haze_depth: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// 清晨最浓时那层霾在低处每格挡掉的光。
const MORNING_HAZE: f32 = 0.0038;

impl Mist {
    pub fn of(sky: &SkyState) -> Self {
        let [east, height, _] = sky.sun_dir;
        // 夜里凉下来才起雾，日出后一两个小时散掉；傍晚太阳快落时才起一点。
        let risen = smooth(-0.35, 0., height);
        let morning = risen * (1. - smooth(0.45, 0.9, height)) * smooth(-0.2, 0.2, east);
        let evening = risen * (1. - smooth(0.05, 0.2, height)) * (1. - smooth(-0.2, 0.2, east));
        let night = 1. - smooth(-0.35, 0., height);
        let (wet, storm) = (sky.overcast.clamp(0., 1.), sky.storm.clamp(0., 1.));
        Self {
            even: 0.0005 + 0.0016 * wet + 0.0012 * storm,
            low: 0.0010 + 0.0055 * morning + 0.0022 * evening + 0.0016 * night + 0.0014 * wet,
            floor: FLOOR,
            depth: 13. + 9. * wet,
            haze: MORNING_HAZE * morning * (1. - wet) + 0.0022 * wet,
            haze_depth: 80. - 40. * wet,
        }
    }

    /// 日光穿过晨霾后偏金，乘到直射光上。雨天的霾不带颜色。
    pub fn gilded(&self, light: Vec3, overcast: f32) -> Vec3 {
        light * Vec3::new(1.04, 0.90, 0.66).powf(self.haze / MORNING_HAZE * (1. - overcast))
    }

    /// 高度 `y` 处每格挡掉的光。着色器里有同一条公式。
    pub fn at(&self, y: f32) -> f32 {
        let up = (y - self.floor).max(0.);
        self.even + self.low * (-up / self.depth).exp() + self.haze * (-up / self.haze_depth).exp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::sky::DayCycle;

    fn at(time: f32) -> Mist {
        Mist::of(&DayCycle::new(time).state())
    }

    #[test]
    fn mornings_are_mistier_than_noon_and_evening() {
        let (morning, noon, evening) = (at(0.27), at(0.5), at(0.73));
        assert!(morning.at(64.) > 5. * noon.at(64.), "{morning:?} {noon:?}");
        assert!(morning.at(64.) > 2. * evening.at(64.));
        assert!(evening.at(64.) > noon.at(64.));
    }

    #[test]
    fn mist_lies_in_the_valleys() {
        let m = at(0.27);
        assert_eq!(m.at(40.), m.at(FLOOR));
        // 霾漫过山腰，按公式这里约是谷底的四分之一。
        assert!(m.at(120.) < 0.3 * m.at(FLOOR));
        // 正午两百格外的山仍看得清。
        assert!((-at(0.5).at(100.) * 200.).exp() > 0.85);
    }

    #[test]
    fn morning_haze_gilds_the_sun_and_noon_does_not() {
        let gild = |m: Mist, wet| m.gilded(Vec3::ONE, wet);
        let morning = gild(at(0.32), 0.);
        assert!(morning.x > 1.2 * morning.z, "{morning}");
        assert_eq!(gild(at(0.5), 0.), Vec3::ONE);
        assert_eq!(gild(at(0.32), 1.), Vec3::ONE);
    }

    #[test]
    fn rain_thickens_the_air_everywhere() {
        let mut sky = DayCycle::new(0.5).state();
        let dry = Mist::of(&sky);
        sky.overcast = 1.;
        assert!(Mist::of(&sky).at(200.) > 4. * dry.at(200.));
    }

    #[test]
    fn mist_never_jumps_through_the_day() {
        let mut last = at(0.).at(64.);
        for k in 1..=2000 {
            let now = at(k as f32 / 2000.).at(64.);
            assert!((now - last).abs() < 4e-4, "{k}");
            last = now;
        }
    }
}
