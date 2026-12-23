//! 差量与 v1 状态的编码兼容、确定性。

use super::{place, Host};
use crate::*;
use mw_runtime::action::Stage;
use mw_runtime::Domain;
use mw_sandbox::doors;
use mw_world::{BlockId, Chunk, ChunkPos, Coord, LocalPos};
use std::collections::BTreeMap;

#[test]
fn stage_codec_roundtrips_and_is_canonical() {
    let mut s = TerrainStage::default();
    s.set([3, 0, -1], BlockId(7));
    s.set([-2, 5, 5], BlockId(1));
    s.set([3, 0, -1], BlockId(9));
    let bytes = s.encode();
    assert_eq!(TerrainStage::decode(&bytes).unwrap(), s);
    assert_eq!(s.get([3, 0, -1]), Some(BlockId(9)));
    assert!(TerrainStage::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(TerrainStage::decode(&extra).is_err());
    // 位置须严格升序，同一差量只有一种编码。
    let mut swapped = Vec::new();
    swapped.extend_from_slice(&2u32.to_le_bytes());
    for (p, b) in [([3, 0, -1], 9u32), ([-2, 5, 5], 1u32)] {
        mw_runtime::put3(&mut swapped, p);
        swapped.extend_from_slice(&b.to_le_bytes());
    }
    assert!(TerrainStage::decode(&swapped).is_err());
    assert!(TerrainStage::default().is_empty());
    let mut far = TerrainStage::default();
    far.set([Coord::MIN, -5, Coord::MAX], BlockId(3));
    far.set([Coord::MAX, 5, Coord::MIN], BlockId(4));
    assert_eq!(TerrainStage::decode(&far.encode()).unwrap(), far);
}

#[test]
fn v1_encoding_matches_handwritten_original_layout() {
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(5), BlockId(1));
    chunk.set(LocalPos::from_index(4095), BlockId(2));
    let state = TerrainV1 {
        placements: 3,
        names: vec!["base:air".into(), "base:stone".into(), "base:planks".into()],
        chunks: BTreeMap::from([
            (ChunkPos::new(-1, 0, 2), chunk),
            (ChunkPos::new(0, 0, 0), Chunk::default()),
        ]),
    };
    // 按旧 `TerrainSystem::encode_state` 的布局逐字段手写。
    let mut want = Vec::new();
    want.extend_from_slice(&3u64.to_le_bytes());
    want.extend_from_slice(&3u32.to_le_bytes());
    for n in ["base:air", "base:stone", "base:planks"] {
        want.extend_from_slice(&(n.len() as u32).to_le_bytes());
        want.extend_from_slice(n.as_bytes());
    }
    want.extend_from_slice(&2u32.to_le_bytes());
    // BTreeMap 按 (x, y, z) 升序，x=-1 在前。
    mw_runtime::put3(&mut want, [-1, 0, 2]); // 32 位下就是三个小端 i32
    for v in [2u32, 5, 1, 4095, 2] {
        want.extend_from_slice(&v.to_le_bytes());
    }
    mw_runtime::put3(&mut want, [0, 0, 0]);
    want.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(encode_v1(&state), want);
    assert_eq!(decode_v1(&want).unwrap(), state);
    assert_eq!(STATE_VERSION, 1);
    assert!(decode_v1(&[want.clone(), vec![0]].concat()).is_err());
    let mut bad = want.clone();
    let mut second = Vec::new();
    mw_runtime::put3(&mut second, [0, 0, 0]);
    let at = bad.len() - second.len() - 4 - 4; // 第二个区块之前的最后一条编号越界
    bad[at..at + 4].copy_from_slice(&99u32.to_le_bytes());
    assert!(decode_v1(&bad).is_err());
}

#[test]
fn same_input_gives_same_plan_stage_and_state() {
    let run = || {
        let mut h = Host::new(&[[0, 0, 0], [0, 1, 0]]);
        let (stone, lc) = (h.id("base:stone"), h.id(doors::WOODEN_DOOR_LOWER_CLOSED));
        let mut plans = Vec::new();
        for (i, intent) in [
            place([1, 1, 1], stone),
            place([0, 15, 0], lc),
            Intent::DoorToggle {
                lower: [0, 15, 0],
                expect: None,
            },
        ]
        .into_iter()
        .enumerate()
        {
            let checked = TerrainDomain::check(&h, &intent).unwrap();
            plans.push(checked.clone());
            h.run(intent, i as u64).unwrap();
        }
        let v1 = TerrainV1 {
            placements: h.state.placements,
            names: Vec::new(),
            chunks: h.chunks.clone(),
        };
        (plans, encode_v1(&v1), h.state.clone())
    };
    assert_eq!(run(), run());
}
