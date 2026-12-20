//! 编码 v1 与系统存读档。

use super::schedule::settle;
use super::*;
use crate::{decode_v1, encode_v1, PhysicsState, PhysicsSystem};
use mw_runtime::System;

fn busy() -> (Host, PhysicsState) {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    let src = host.source();
    host.put([0, 0, 0], src);
    host.put([3, 4, 3], host.sand);
    host.put([-2, 2, 2], host.flower);
    for p in [[0, 0, 0], [3, 4, 3], [-2, 2, 2]] {
        state.notify_changed(&host, p);
    }
    state.advance(&host, 130);
    (host, state)
}

#[test]
fn roundtrip_keeps_queues_and_owed_time() {
    let (_, state) = busy();
    assert!(state.pending_fluid() > 0 && state.owed_fluid_ms() > 0);
    let bytes = encode_v1(&state);
    let back = decode_v1(&bytes).unwrap();
    assert_eq!(back, state);
    assert_eq!(encode_v1(&back), bytes);
}

#[test]
fn restored_state_continues_like_the_original() {
    let (mut host, mut state) = busy();
    let (mut copy_host, copy_state) = busy();
    let mut restored = decode_v1(&encode_v1(&copy_state)).unwrap();
    settle(&mut host, &mut state, 1500);
    settle(&mut copy_host, &mut restored, 1500);
    assert_eq!(encode_v1(&state), encode_v1(&restored));
    assert_eq!(host.snapshot(8), copy_host.snapshot(8));
}

#[test]
fn rejects_bad_bytes() {
    let (_, state) = busy();
    let bytes = encode_v1(&state);
    assert!(decode_v1(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode_v1(&extra).is_err());
    // 流体步数超过现时毫秒所能容纳的步数。
    let mut bad = bytes;
    bad[8..16].copy_from_slice(&1000u64.to_le_bytes());
    assert!(decode_v1(&bad).is_err());
}

#[test]
fn empty_state_has_fixed_layout() {
    assert_eq!(encode_v1(&PhysicsState::new()), [0u8; 36]);
}

#[test]
fn system_saves_and_restores() {
    let (_, state) = busy();
    let sys = PhysicsSystem::with_state(state.clone());
    assert_eq!(sys.name(), "base:physics");
    assert_eq!(sys.version(), 1);
    let back = sys.restore(1, &sys.save()).unwrap();
    assert_eq!(back.state(), &state);
    assert!(sys.restore(2, &sys.save()).is_err());
    assert_eq!(sys.snapshot().now_ms, 130);
}
