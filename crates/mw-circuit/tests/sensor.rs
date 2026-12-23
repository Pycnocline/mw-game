//! 传感器：时钟只认游戏时间，其余看宿主报来的现状。

use mw_circuit::*;
use mw_world::Registry;

const AT: Cell = [0, 0, 0];
const LAMP: Cell = [1, 0, 0];

fn wired(sensor: Sensor) -> Site {
    let mut site = Site::new();
    site.edit(AT, Some(Piece::Sensor(sensor)));
    site.edit(LAMP, Some(Piece::Lamp(Look::Off)));
    site.advance(0, &[]);
    site
}

fn level_at(site: &mut Site, now: u64) -> u8 {
    site.advance(now, &[]);
    site.level(LAMP)
}

#[test]
fn clock_pulses_on_game_time_however_it_is_advanced() {
    let mut fine = wired(Sensor::Clock(1));
    let mut coarse = wired(Sensor::Clock(1));
    for now in (0..=8_000).step_by(17) {
        fine.advance(now, &[]);
    }
    for now in [2_100, 6_050, 8_000] {
        coarse.advance(now, &[]);
    }
    fine.advance(8_100, &[]);
    coarse.advance(8_100, &[]);
    assert_eq!(fine.level(LAMP), coarse.level(LAMP));
    assert!(fine.level(LAMP) > 0, "周期开头有脉冲");
    assert_eq!(level_at(&mut fine, 9_000), 0, "两秒周期的后半段是断的");
    assert!(level_at(&mut fine, 10_100) > 0);
}

#[test]
fn daylight_sensor_follows_the_sky_and_can_be_inverted() {
    for inverted in [false, true] {
        let mut site = wired(Sensor::Daylight { inverted });
        assert_eq!(level_at(&mut site, 200) > 0, !inverted);
        site.sense(Senses {
            night: true,
            ..Senses::default()
        });
        assert_eq!(level_at(&mut site, 400) > 0, inverted);
    }
}

#[test]
fn moon_strength_and_presence() {
    let mut moon = wired(Sensor::Moon);
    moon.sense(Senses {
        moon: 4,
        ..Senses::default()
    });
    moon.advance(200, &[]);
    assert_eq!(moon.level(AT), 5);

    let mut player = wired(Sensor::Player);
    let mut mob = wired(Sensor::Mob);
    let seen = |d: i32| Senses {
        players: vec![[d, 0, 0]],
        mobs: vec![[0, 0, d]],
        ..Senses::default()
    };
    for (d, near_player, near_mob) in [(8, true, true), (9, false, true), (25, false, false)] {
        player.sense(seen(d));
        mob.sense(seen(d));
        let now = 200 * d as u64;
        assert_eq!(level_at(&mut player, now) > 0, near_player, "{d}");
        assert_eq!(level_at(&mut mob, now) > 0, near_mob, "{d}");
    }
}

#[test]
fn settings_cycle_and_every_variant_has_its_own_block() {
    let mut reg = Registry::new();
    register_blocks(&mut reg).unwrap();
    let pieces = Pieces::of_registry(&reg);
    let mut at = Piece::Sensor(Sensor::Clock(0));
    let mut names = Vec::new();
    for _ in 0..6 {
        assert!(pieces.id(at).is_some(), "{}", at.name());
        names.push(at.name());
        at = activate(at).unwrap();
    }
    assert_eq!(at, Piece::Sensor(Sensor::Clock(0)));
    assert_eq!(names[1], "base:clock_block_2");
    assert!(activate(Piece::Sensor(Sensor::Player)).is_none());
}
