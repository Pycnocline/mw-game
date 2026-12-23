use super::*;
use crate::{decode_v1, encode_v1, Exposure};

#[test]
fn entities_are_hit_once_harder_up_close_and_pushed_away() {
    let mut land = Land::new(32);
    land.charge(&[[0; 3]]);
    let mut s = fire(&land, &[[0; 3]]);
    land.step(&mut s, STEP_MS);
    let hit = |p: Pos| s.expose(&mut Exposure::default(), p);
    let (near, far) = (hit([2, 0, 0]).unwrap(), hit([5, 0, 0]).unwrap());
    assert!(near.force > far.force);
    assert!(near.push[0] > 0 && near.push[2] == 0);
    assert!(hit([-3, 0, 0]).unwrap().push[0] < 0);
    assert_eq!(hit([20, 0, 0]), None);

    let mut e = Exposure::default();
    assert!(s.expose(&mut e, [2, 0, 0]).is_some());
    assert_eq!(s.expose(&mut e, [2, 0, 0]), None, "同一下不算两次");
    // 事后走进弹坑不受伤。
    let mut late = Exposure::default();
    s.close_round();
    assert_eq!(s.expose(&mut late, [20, 0, 0]), None);
    assert_eq!(s.expose(&mut late, [1, 0, 0]), None);
}

/// 一次推进走完好几步，中途传完的波也要算到。
#[test]
fn a_wave_that_fades_inside_one_advance_still_hurts() {
    let mut land = Land::new(32);
    land.charge(&[[0; 3]]);
    let mut s = fire(&land, &[[0; 3]]);
    s.advance(&land, 4 * STEP_MS);
    assert!(s.wave.is_none());
    assert!(s.expose(&mut Exposure::default(), [3, 0, 0]).is_some());
    s.close_round();
    s.advance(&land, 5 * STEP_MS);
    assert_eq!(s.expose(&mut Exposure::default(), [3, 0, 0]), None);
}

/// 站着不动的实体受的总伤害。`steps` 是每轮推进几步，`save` 为真时每轮之后存档重读。
fn total(steps: u64, save: bool) -> u32 {
    let mut land = Land::new(80);
    let row: Vec<Pos> = (0..24).map(|i| [i * 3 - 60, 0, 0]).collect();
    land.charge(&row);
    let mut s = fire(&land, &row[..1]);
    let (mut e, mut sum) = (Exposure::default(), 0);
    while !s.is_idle() {
        land.tick(&mut s, steps * STEP_MS);
        sum += s.expose(&mut e, [-20, 0, 3]).map_or(0, |h| h.damage);
        s.close_round();
        if save {
            s = decode_v1(&encode_v1(&s)).unwrap();
            e = Exposure::default();
            // 读档后头一次推进：有没传完的波就停着不动；没有的话到期的炸药照常炸，算新的一下。
            let had_wave = s.wave.is_some();
            let out = land.tick(&mut s, STEP_MS);
            let hit = s.expose(&mut e, [-20, 0, 3]);
            if had_wave {
                assert!(out.is_empty());
                assert_eq!(hit, None);
            }
            sum += hit.map_or(0, |h| h.damage);
            s.close_round();
        }
    }
    sum
}

#[test]
fn total_damage_does_not_depend_on_how_long_a_round_is() {
    let once = total(1, false);
    assert!(once > 10, "{once}");
    for steps in 2..=4 {
        assert_eq!(total(steps, false), once, "每轮 {steps} 步");
    }
}

#[test]
fn saving_and_loading_never_hurts_twice() {
    assert_eq!(total(1, true), total(1, false));
}
