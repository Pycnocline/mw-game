//! 与单机 v1 三个状态域的逐字节兼容，手工拼出期望字节。

use super::*;
use mw_runtime::action::Stage;
use mw_runtime::actors_save::{ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN};
use mw_runtime::System;

fn le32(v: &mut Vec<u8>, x: i32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn expected_actors() -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&1u32.to_le_bytes()); // 版本
    v.extend_from_slice(&1u64.to_le_bytes()); // next_id
    v.extend_from_slice(&1u32.to_le_bytes()); // 活跃数
    v.extend_from_slice(&0u64.to_le_bytes()); // id
    v.extend_from_slice(&1u32.to_le_bytes()); // 种类槽位 base:moth
                                              // 位置随坐标宽度写（默认 32 位即旧格式）；速度和朝向恒为 i32。
    [1000, 2000, 3000]
        .iter()
        .for_each(|&x| mw_runtime::put(&mut v, x));
    [0, 0, 0, 0].iter().for_each(|&x| le32(&mut v, x));
    v.push(1); // 临时
    v.extend_from_slice(&0u64.to_le_bytes()); // next_turn_ms
    [0, 0, 0].iter().for_each(|&x| le32(&mut v, x)); // 余数
    v.extend_from_slice(&0u32.to_le_bytes()); // 停放数
    v
}

fn expected_names() -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&1u32.to_le_bytes());
    v.extend_from_slice(&2u32.to_le_bytes());
    for n in ["base:cow", "base:moth"] {
        v.extend_from_slice(&(n.len() as u32).to_le_bytes());
        v.extend_from_slice(n.as_bytes());
    }
    v
}

fn expected_clock() -> Vec<u8> {
    let mut v = 1u32.to_le_bytes().to_vec();
    v.extend_from_slice(&0u64.to_le_bytes());
    v
}

#[test]
fn group_matches_hand_built_legacy_bytes() {
    let mut s = state();
    spawn(&mut s, "base:moth", [1000, 2000, 3000]);
    let g = encode_group(&s);
    assert_eq!(g[0], (ACTORS_DOMAIN, expected_actors()));
    assert_eq!(g[1], (ACTOR_NAMES_DOMAIN, expected_names()));
    assert_eq!(g[2], (ACTOR_CLOCK_DOMAIN, expected_clock()));
}

#[test]
fn legacy_bytes_import_and_roundtrip() {
    let legacy = |d: &str| match d {
        ACTORS_DOMAIN => Some(expected_actors()),
        ACTOR_NAMES_DOMAIN => Some(expected_names()),
        ACTOR_CLOCK_DOMAIN => Some(expected_clock()),
        _ => None,
    };
    let s = decode_group(&state(), legacy).unwrap();
    assert_eq!(s.book.get(0).unwrap().pose.pos_mm, [1000, 2000, 3000]);
    assert_eq!(encode_group(&s)[0].1, expected_actors());
    let missing = decode_group(&state(), |_| None).unwrap();
    assert_eq!((missing.book.len(), missing.clock_ms), (0, 0));
    let bad = |d: &str| (d == ACTORS_DOMAIN).then(expected_actors);
    let one_name = |d: &str| match d {
        ACTOR_NAMES_DOMAIN => {
            let mut v = 1u32.to_le_bytes().to_vec();
            v.extend_from_slice(&1u32.to_le_bytes());
            v.extend_from_slice(&8u32.to_le_bytes());
            v.extend_from_slice(b"base:cow");
            Some(v)
        }
        _ => bad(d),
    };
    assert!(decode_group(&state(), one_name).is_err());
}

#[test]
fn system_save_restore_and_snapshot() {
    let mut s = state();
    spawn(&mut s, "base:cow", [0; 3]);
    run(
        &mut s,
        Op::Advance {
            until_ms: 8_000,
            loaded_regions: vec![chunk(0, 0)],
            sim_regions: None,
        },
    )
    .unwrap();
    let sys = ActorsSystem::new(s);
    let bytes = sys.save();
    let back = sys.restore(1, &bytes).unwrap();
    assert_eq!(back.state().book, sys.state().book);
    assert_eq!(back.state().clock_ms, 8_000);
    assert!(sys.restore(2, &bytes).is_err());
    let snap = sys.snapshot();
    assert_eq!(
        (snap.actors.len(), snap.parked, snap.clock_ms),
        (1, 0, 8_000)
    );
    assert_eq!(snap.kinds, ["base:cow", "base:moth"]);
}

#[test]
fn stage_codec_roundtrip_and_rejects_garbage() {
    let s = state();
    let mut stage = ActorsStage::default();
    let op = Op::Spawn {
        kind: "base:cow".into(),
        pos_mm: [5, 6, 7],
    };
    ActorsDomain::apply(&s, &mut stage, &op).unwrap();
    let bytes = stage.encode();
    assert_eq!(ActorsStage::decode(&bytes).unwrap(), stage);
    assert!(ActorsStage::decode(&[0, 0, 0, 0, 0]).unwrap().is_empty());
    assert!(ActorsStage::decode(&[9]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(ActorsStage::decode(&extra).is_err());
}

#[test]
fn manifest_is_consistent() {
    assert_eq!(MANIFEST.domains, &[ACTORS_ID]);
}
