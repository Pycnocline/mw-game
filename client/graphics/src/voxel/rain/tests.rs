//! 雨盒子的边长和云层上下的雨量。
use super::*;

/// 云底以下照常下，穿过云层越来越稀，云上没有。
#[test]
fn no_rain_falls_above_the_clouds() {
    for (tier, middle) in [(Tier::Low, 194.5), (Tier::High, 301.), (Tier::Top, 301.)] {
        assert_eq!(rain_left(tier, 100.), 1.);
        assert!((rain_left(tier, middle) - 0.5).abs() < 1e-3);
        assert_eq!(rain_left(tier, 400.), 0.);
    }
    assert_eq!(rain_left(Tier::Baseline, 400.), 1.);
}

/// 云底的高度和着色器里写的是同一个。
#[test]
fn the_cloud_base_matches_the_shaders() {
    let low = include_str!("../shaders/block_clouds.wgsl");
    let high = include_str!("../shaders/clouds.wgsl");
    for (source, name, tier) in [
        (low, "CLOUD_BASE", Tier::Low),
        (high, "CLOUD_LOW", Tier::High),
    ] {
        let base = rain_cloud(tier).unwrap()[0];
        assert!(
            source.contains(&format!("const {name} = {base}.;")),
            "{name}"
        );
    }
}

/// 渲染原点每次挪 4096 格的倍数，盒子排整数个，雨滴才不会换地方。
#[test]
fn the_box_repeats_every_time_the_origin_moves() {
    let sides = SOURCE
        .lines()
        .find_map(|l| l.strip_prefix("const BOX = vec3("))
        .unwrap();
    let sides: Vec<f64> = sides
        .trim_end_matches(");")
        .split(", ")
        .map(|n| n.parse().unwrap())
        .collect();
    for side in [sides[0], sides[2]] {
        let count = 4096. / side;
        assert!((count - count.round()).abs() < 1e-9, "{side}");
    }
}
