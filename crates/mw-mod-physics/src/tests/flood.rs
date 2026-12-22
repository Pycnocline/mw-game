//! 爆炸缺口灌水与深水侧面流出。

use super::{Host, STONE};
use crate::{decode_v1, encode_v1, PhysicsState, Pos, FLOOD_DELAY_STEPS};
use mw_world::{BlockRegistry, AIR};

/// x 在 `-16..0` 是深 8 格的海，x = 0..4 是石堤。
fn shore() -> Host {
    let mut h = Host::new();
    let water = h.source();
    for y in 0..8 {
        for z in -16..32 {
            for x in -16..4 {
                h.put([x, y, z], if x < 0 { water } else { STONE });
            }
        }
    }
    h
}

/// 炸掉石堤和一片海床下面的坑，返回炸掉的格子。
fn blow(h: &mut Host) -> Vec<Pos> {
    let mut removed = Vec::new();
    for y in -6..8 {
        for z in 0..16 {
            for x in 0..24 {
                if h.get([x, y, z]) == STONE {
                    h.put([x, y, z], AIR);
                    removed.push([x, y, z]);
                }
            }
        }
    }
    removed
}

fn run(h: &mut Host, state: &mut PhysicsState, from: u64, to: u64) {
    for ms in (from..to).step_by(50) {
        let out = state.advance(h, ms + 50);
        for (p, b) in out.sets {
            h.put(p, b);
        }
    }
}

fn dry(h: &Host, cells: &[Pos]) -> usize {
    let water = h.source();
    cells.iter().filter(|&&p| h.get(p) != water).count()
}

#[test]
fn a_crater_beside_the_sea_fills_to_the_waterline() {
    let mut h = shore();
    let removed = blow(&mut h);
    let mut state = PhysicsState::new();
    state.notify_changed_many(&h, &removed);
    state.flood_after_blast(&h, &removed, 62);
    run(&mut h, &mut state, 0, FLOOD_DELAY_STEPS * 50 - 50);
    assert!(dry(&h, &removed) > removed.len() / 2, "爆炸刚停不马上灌");
    run(&mut h, &mut state, FLOOD_DELAY_STEPS * 50 - 50, 3000);
    assert_eq!(dry(&h, &removed), 0);
    assert_eq!(state.pending_flood(), 0);
    assert_eq!(h.get([10, 8, 5]), AIR, "不高过水面");
}

#[test]
fn a_bucket_pool_does_not_flood() {
    let mut h = Host::new();
    let water = h.source();
    for z in 0..8 {
        for x in -8..0 {
            h.put([x, 0, z], water);
        }
    }
    h.put([0, 0, 0], AIR);
    let mut state = PhysicsState::new();
    state.flood_after_blast(&h, &[[0, 0, 0]], 62);
    assert_eq!(state.pending_flood(), 0);
}

#[test]
fn water_above_the_ceiling_only_floods_up_to_it() {
    let mut h = shore();
    let removed = blow(&mut h);
    let mut state = PhysicsState::new();
    state.flood_after_blast(&h, &removed, 3);
    run(&mut h, &mut state, 0, 3000);
    assert_eq!(h.get([10, 3, 5]), h.source());
    assert_ne!(h.get([10, 4, 5]), h.source());
}

#[test]
fn a_flood_survives_saving_halfway() {
    let mut h = shore();
    let removed = blow(&mut h);
    let mut state = PhysicsState::new();
    state.flood_after_blast(&h, &removed, 62);
    run(&mut h, &mut state, 0, 1100);
    assert!(state.pending_flood() > 0);
    let mut back = decode_v1(&encode_v1(&state)).unwrap();
    assert_eq!(back, state);
    run(&mut h, &mut back, 1100, 3000);
    assert_eq!(dry(&h, &removed), 0);
}

#[test]
fn deep_water_pours_out_of_an_opened_side() {
    let mut h = shore();
    for x in 0..4 {
        h.put([x, 4, 8], AIR);
    }
    let mut state = PhysicsState::new();
    state.notify_changed_many(&h, &[[0, 4, 8], [1, 4, 8], [2, 4, 8], [3, 4, 8]]);
    run(&mut h, &mut state, 0, 3000);
    let flow = h.get([0, 4, 8]);
    assert!(h.reg.fluid(flow).is_some(), "水下的侧面破开也要流水");
}
