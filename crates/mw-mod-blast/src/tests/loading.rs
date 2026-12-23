use super::*;
use crate::{decode_v1, encode_v1};

/// 引信在没加载的区块里到期，不变成哑炮，区块回来后照常起爆。
#[test]
fn a_charge_waits_for_its_chunk_to_load() {
    let mut land = Land::new(32);
    land.charge(&[[0; 3]]);
    let mut s = fire(&land, &[[0; 3]]);
    land.away.insert([0; 3]);
    for _ in 0..40 {
        assert!(land.tick(&mut s, STEP_MS).is_empty());
    }
    assert!(s.is_lit([0; 3]));
    land.away.clear();
    let (broken, fired, _) = land.run(&mut s, STEP_MS);
    assert!(fired == 1 && broken > 20, "{fired} {broken}");
}

/// 炸到一半存档，读回时周围的区块还没载入：等它们回来再接着炸，坑和没存过档一样。
#[test]
fn loading_mid_blast_waits_for_the_world_around_it() {
    let play = |save: bool| {
        let mut land = Land::new(96);
        let sites = cube(10, [-5, -8, -5]);
        land.charge(&sites);
        let mut s = fire(&land, &sites);
        land.step(&mut s, STEP_MS);
        if save {
            s = decode_v1(&encode_v1(&s)).unwrap();
            // 由远到近载入，最中间的最后才来。
            let mut all = cube(12, [-6; 3]);
            all.sort_by_key(|c| {
                std::cmp::Reverse(c.iter().map(|v| v * v).sum::<mw_runtime::Coord>())
            });
            land.away.extend(all.iter().copied());
            for c in all.chunks(36) {
                assert!(land.tick(&mut s, STEP_MS).is_empty());
                c.iter().for_each(|c| {
                    land.away.remove(c);
                });
            }
        }
        land.run(&mut s, STEP_MS);
        land.over
    };
    assert!(play(false) == play(true));
}

/// 走远了再也不回来：等够时间就把剩下的炸完，不会永远占着。
#[test]
fn a_wave_left_behind_does_not_wait_forever() {
    let mut land = Land::new(64);
    let sites = cube(10, [-5, -8, -5]);
    land.charge(&sites);
    let mut s = fire(&land, &sites);
    land.step(&mut s, STEP_MS);
    assert!(!s.is_idle());
    land.away.extend(cube(8, [-4; 3]));
    let mut steps = 0;
    while s.wave.as_ref().is_some_and(|w| !w.settled()) {
        land.tick(&mut s, STEP_MS);
        steps += 1;
        assert!(steps < 400);
    }
    assert!(steps > 100);
}

/// 散在许多区块里的炸药一步铺不开，分几步起爆，一个也不少。
#[test]
fn scattered_charges_are_spread_over_several_steps() {
    let mut land = Land::new(160);
    let sites: Vec<Pos> = (0..289)
        .map(|i| [i % 17 * 16 - 136, 40, i / 17 * 16 - 136])
        .collect();
    land.charge(&sites);
    let mut s = fire(&land, &sites);
    let first = land.step(&mut s, STEP_MS).fired.len();
    assert_eq!(first, 256);
    let (_, fired, _) = land.run(&mut s, STEP_MS);
    assert_eq!(first + fired, sites.len());
}

/// 每步结束时的状态与存档读回的一致：只剩作废格的波不会多占一步。
#[test]
fn a_state_settles_at_the_same_step_as_its_saved_copy() {
    let mut land = Land::new(48);
    let sites = cube(6, [0, -6, 0]);
    land.charge(&sites);
    let mut s = fire(&land, &sites[..40]);
    while !s.is_idle() {
        land.tick(&mut s, STEP_MS);
        let copy = decode_v1(&encode_v1(&s)).unwrap();
        assert_eq!(copy.is_idle(), s.is_idle());
        let live = s
            .wave
            .as_ref()
            .is_some_and(|w| w.pending().next().is_some());
        assert_eq!(live, s.wave.as_ref().is_some_and(|w| !w.settled()));
    }
}
