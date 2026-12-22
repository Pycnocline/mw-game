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

/// 转过一点点时只换方向，和整套重算对得上。
#[test]
fn turning_a_little_matches_a_full_update() {
    for time in [0.2, 0.26, 0.45, 0.7, 0.76, 0.9] {
        let mut day = at(time);
        let next = at(time + 0.00006);
        if day.by_sun != next.by_sun {
            continue;
        }
        day.turn(next.sun.body.dir);
        assert_eq!(day.main.dir, next.main.dir, "{time}");
        assert_eq!(day.bodies().map(|b| b.dir), next.bodies().map(|b| b.dir));
        assert!(day.cloud.distance(next.cloud) < 0.01, "{time}");
    }
}
