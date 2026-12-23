//! 离原点很远时，落沙、流水、失去支撑和爆炸灌水要和原点处一样（Issue #2474）。

use super::*;
use crate::{decode_v1, encode_v1, PhysicsState};
use mw_world::{from_i64, Coord};

fn far() -> impl Iterator<Item = Coord> {
    [
        2_000_000_000,
        (1 << 31) + 4096,
        -(1 << 31) - 4096,
        99_900_000_000,
        -99_900_000_000,
    ]
    .into_iter()
    .filter_map(from_i64)
}

/// 跑一遍同一场景，返回每一步相对 `off` 的写入；半路经一次存读档。
fn trace(off: Coord) -> Vec<(u64, [Coord; 3], BlockId)> {
    let at = |x: i32, y: i32, z: i32| [off + coord(x), coord(y), off + coord(z)];
    let mut host = Host::at(off);
    // 海：8 层深；旁边挖掉的石坑由爆炸灌水补满。
    let source = host.source();
    for y in 0..8 {
        for z in -16..32 {
            for x in -16..4 {
                host.put(at(x, y, z), if x < 0 { source } else { STONE });
            }
        }
    }
    let mut removed = Vec::new();
    for y in 0..8 {
        for z in 0..8 {
            for x in 0..4 {
                host.put(at(x, y, z), air());
                removed.push(at(x, y, z));
            }
        }
    }
    let (sand, flower) = (host.sand, host.flower);
    host.put(at(8, 6, 3), sand);
    host.put(at(9, 3, 3), flower);
    let mut state = PhysicsState::new();
    state.notify_changed_many(&host, &removed);
    state.notify_changed(&host, at(8, 6, 3));
    state.notify_changed(&host, at(9, 3, 3));
    state.flood_after_blast(&host, &removed, 62);
    let mut out = Vec::new();
    for step in 1..=60 {
        let proposed = state.advance(&host, step * 50);
        for &(p, id) in &proposed.sets {
            out.push((step, [p[0] - off, p[1], p[2] - off], id));
        }
        host.apply(&proposed);
        if step == 10 {
            state = decode_v1(&encode_v1(&state)).unwrap();
        }
    }
    assert!(!out.is_empty());
    out
}

#[test]
fn physics_far_away_matches_the_origin() {
    let near = trace(0);
    for off in far() {
        assert_eq!(trace(off), near, "偏移 {off}");
    }
}
