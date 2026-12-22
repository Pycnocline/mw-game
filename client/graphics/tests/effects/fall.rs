//! 雨雪下落的画面检查。

use super::*;
use mw_scene::voxel::rain::Precipitation;

/// 各档都画雨；关掉效果、雨停或整片有遮挡时，画面和没下雨一样。
#[test]
fn rain_falls_only_under_open_sky() {
    for pack in [
        ShaderPack::builtin(),
        ShaderPack::builtin_low(),
        ShaderPack::builtin_high(),
    ] {
        let Some(mut r) = open(&pack) else { return };
        let look = Vec3::new(0., -0.5, 0.8);
        let mut fall = |amount: f32, roof: bool, effects: Effects, kind: Precipitation| {
            let mut cover = RainCover::default();
            cover.refresh(
                [8., 10., -5.],
                1,
                |[_, y, _]| Some(!roof && y >= 1),
                |_| 0.,
                |_, _| kind,
            );
            r.voxels().expect("区块").0.set_rain(amount, &cover, 0.);
            shot(&mut r, effects, 0.42, look)
        };
        let snow = fall(1., false, Effects::ALL, Precipitation::Snow);
        let none = fall(1., false, Effects::ALL, Precipitation::None);
        let mut rain = |amount, roof, effects| fall(amount, roof, effects, Precipitation::Rain);
        let dry = rain(0., false, Effects::ALL);
        let wet = rain(1., false, Effects::ALL);
        assert!(wet != dry, "{:?} 没画出雨", pack.tier);
        assert!(snow != dry && snow != wet, "{:?} 没画出雪", pack.tier);
        assert!(none == dry, "干燥地区不该落东西");
        assert!(dry == rain(1., true, Effects::ALL), "屋顶下漏雨");
        assert!(dry == rain(1., false, Effects::ALL.without(Effects::RAIN)));
        assert!(dry == rain(0., false, Effects::ALL), "雨停后还有雨丝");
    }
}
