use super::*;
use crate::{decode_v1, encode_v1};
use mw_runtime::Coord;

/// 炸到一半存档再读回，与一口气炸完相同。
#[test]
fn saving_mid_blast_does_not_change_the_outcome() {
    let play = |save: bool| {
        let mut land = Land::new(96);
        let sites = cube(9, [-5, -6, -5]);
        land.charge(&sites);
        let mut s = fire(&land, &sites[..200]);
        let mut busy = 0;
        while !s.is_idle() {
            let now = s.now_ms() + STEP_MS;
            land.step(&mut s, now);
            if save {
                let bytes = encode_v1(&s);
                busy += usize::from(s.wave.as_ref().is_some_and(|w| !w.settled()));
                s = decode_v1(&bytes).unwrap();
                assert_eq!(encode_v1(&s), bytes);
                if s.wave.is_some() {
                    let now = s.now_ms() + STEP_MS;
                    assert!(land.step(&mut s, now).is_empty(), "读档后先停一次");
                }
            }
        }
        assert!(!save || busy > 3, "要在传播途中存过档");
        land.over
    };
    assert!(play(false) == play(true));
}

#[test]
fn damaged_bytes_are_rejected() {
    let mut land = Land::new(32);
    let sites = cube(9, [0, -9, 0]);
    land.charge(&sites);
    let mut s = fire(&land, &sites);
    s.advance(&land, STEP_MS);
    assert!(!s.wave.as_ref().unwrap().settled());
    let bytes = encode_v1(&s);
    for cut in (0..bytes.len()).step_by(997) {
        assert!(decode_v1(&bytes[..cut]).is_err());
    }
    let mut long = bytes.clone();
    long.push(0);
    assert!(decode_v1(&long).is_err());
}

/// 存档坏了几位：要么拒绝，要么读出的状态还能照常推进，不崩也不停在原地。
#[test]
fn flipped_bits_never_break_the_simulation() {
    let mut land = Land::new(32);
    let sites = cube(4, [0, -4, 0]);
    land.charge(&sites);
    let mut s = fire(&land, &sites[..8]);
    s.ignite(&land, &sites, 900);
    s.advance(&land, STEP_MS);
    let bytes = encode_v1(&s);
    let (mut seed, mut kept) = (7u32, 0);
    for round in 0..800 {
        let mut bad = bytes.clone();
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        // 一半落在开头的时钟与引信上，那里每一位都有含义。
        let span = if round % 2 == 0 { 400 } else { bad.len() * 8 };
        let bit = (seed >> 7) as usize % span;
        bad[bit / 8] ^= 1 << (bit % 8);
        let Ok(mut s) = decode_v1(&bad) else {
            continue;
        };
        kept += 1;
        if round % 32 < 2 {
            for _ in 0..12 {
                let now = s.now_ms() + 2 * STEP_MS;
                s.advance(&land, now);
            }
            encode_v1(&s);
        }
    }
    assert!(kept > 0);
}

#[test]
fn absurd_clocks_fuses_and_places_are_rejected() {
    let mut land = Land::new(32);
    land.charge(&[[0; 3]]);
    let mut s = BlastState::at(1_000);
    assert_eq!(
        s.ignite(&land, &[[0; 3]], u64::MAX),
        1,
        "过长的引信按上限算"
    );
    let good = encode_v1(&s);
    assert!(decode_v1(&good).is_ok());
    let with = |at: usize, v: &[u8]| {
        let mut b = good.clone();
        b[at..at + v.len()].copy_from_slice(v);
        decode_v1(&b)
    };
    assert!(with(0, &u64::MAX.to_le_bytes()).is_err(), "时钟");
    assert!(with(24, &u32::MAX.to_le_bytes()).is_err(), "速度");
    assert!(with(28, &[200]).is_err(), "起点个数");
    // 一组原点坐标占多少字节随坐标宽度变，后面的偏移跟着它算。
    let mut origin = Vec::new();
    mw_runtime::put3(&mut origin, [0; 3]);
    let (n, one) = (origin.len(), origin.len() / 3);
    let lit = 29 + n + 8 + 4;
    assert!(with(29 + n, &u64::MAX.to_le_bytes()).is_err(), "起爆步");
    let mut far = Vec::new();
    mw_runtime::put(&mut far, Coord::MAX);
    let mut bad = good.clone();
    bad.splice(lit..lit + one, far);
    assert!(decode_v1(&bad).is_err(), "坐标");
    assert!(with(lit + n, &u64::MAX.to_le_bytes()).is_err(), "到期步");
    assert!(with(lit + n + 8, &[2]).is_err(), "标记");
}
