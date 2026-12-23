//! 区域增量追加、自动压紧、Fast64 校验和、双读兼容与崩溃注入测试（#1210）。

use mw_coord::coord;
use mw_save::region_v2::{
    append_or_compact, decode_recover, decode_strict, encode_base, encode_delta, get_chunk_bytes,
    COMPACT_APPENDS,
};
use mw_save::{
    decode_region, decode_region_chain, decode_state, encode_chunk, encode_region_v1,
    encode_region_v2, encode_state_v2, fast_checksum64, fnv1a_32, ChecksumAlgo, SaveError,
};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeMap;

fn make_chunk(seed: usize) -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    for k in 0..32 {
        let idx = (seed * 37 + k * 89) % 4096;
        c.set(LocalPos::from_index(idx), BlockId(2));
    }
    c
}

fn enc(c: &Chunk) -> Vec<u8> {
    encode_chunk(c, &|id| id)
}

#[test]
fn fast_checksum64_is_deterministic_and_sensitive_to_every_byte() {
    for len in [0usize, 1, 3, 4, 7, 8, 15, 31, 32, 33, 64, 127, 4096] {
        let data: Vec<u8> = (0..len).map(|i| (i * 19 + 7) as u8).collect();
        let a = fast_checksum64(&data);
        let b = fast_checksum64(&data);
        assert_eq!(a, b);
        if len > 0 {
            let mut flipped = data.clone();
            flipped[len / 2] ^= 1;
            assert_ne!(fast_checksum64(&flipped), a, "len={len}");
        }
    }
    let sample = b"mw-save-checksum-check";
    let hex64 = ChecksumAlgo::Fast64.format_hex(fast_checksum64(sample));
    assert_eq!(hex64.len(), 16);
    assert_eq!(
        ChecksumAlgo::parse_hex(&hex64),
        Some((ChecksumAlgo::Fast64, fast_checksum64(sample)))
    );
    let hex32 = ChecksumAlgo::Fnv1a32.format_hex(u64::from(fnv1a_32(sample)));
    assert_eq!(hex32.len(), 8);
    assert_eq!(
        ChecksumAlgo::parse_hex(&hex32),
        Some((ChecksumAlgo::Fnv1a32, u64::from(fnv1a_32(sample))))
    );
    assert_eq!(ChecksumAlgo::parse_hex("abcd"), None);
}

#[test]
fn region_v2_append_compaction_and_binary_lookup() {
    let mut base = BTreeMap::new();
    for i in 0..16i32 {
        base.insert(
            ChunkPos::new(coord(i % 8), coord(i / 8), 0),
            enc(&make_chunk(i as usize)),
        );
    }
    let mut bytes = encode_base(&base);
    let (_, meta0) = decode_strict(&bytes).unwrap();
    assert_eq!(meta0.append_count, 1);
    assert_eq!(meta0.entry_count, 16);

    let mut expected = base.clone();
    for round in 1..COMPACT_APPENDS {
        let pos = ChunkPos::new(0, 0, 0);
        let val = enc(&make_chunk(100 + round as usize));
        let mut upd = BTreeMap::new();
        upd.insert(pos, val.clone());
        expected.insert(pos, val.clone());
        let (next, compacted) = append_or_compact(&bytes, &upd).unwrap();
        let will_compact = round + 1 >= COMPACT_APPENDS;
        if will_compact {
            assert!(!compacted, "round={round} 尚未达到压紧阈值");
            bytes = next;
            break;
        }
        assert!(!compacted, "round={round}");
        assert!(next.len() > bytes.len());
        assert_eq!(get_chunk_bytes(&next, pos).unwrap(), Some(val));
        assert_eq!(
            get_chunk_bytes(&next, ChunkPos::new(7, 7, 7)).unwrap(),
            None
        );
        bytes = next;
    }
    // 再追加一次触发自动压紧。
    let pos = ChunkPos::new(0, 0, 0);
    let val = enc(&make_chunk(999));
    let mut upd = BTreeMap::new();
    upd.insert(pos, val.clone());
    expected.insert(pos, val);
    let (compacted_bytes, compacted) = append_or_compact(&bytes, &upd).unwrap();
    assert!(compacted);
    assert!(compacted_bytes.len() < bytes.len());
    let (got, meta) = decode_strict(&compacted_bytes).unwrap();
    assert_eq!(meta.append_count, 1);
    assert_eq!(got, expected);
}

#[test]
fn region_v2_truncated_tail_and_partial_footer_recover_previous_frame() {
    let mut base = BTreeMap::new();
    let p0 = ChunkPos::new(0, 0, 0);
    let p1 = ChunkPos::new(1, 0, 0);
    base.insert(p0, enc(&make_chunk(1)));
    let v1 = encode_base(&base);
    let mut upd = BTreeMap::new();
    upd.insert(p1, enc(&make_chunk(2)));
    let (v2, compacted) = append_or_compact(&v1, &upd).unwrap();
    assert!(!compacted);

    // 截断追加尾（少掉 30 字节）与半截文件尾（少掉 5 字节）。
    for cut in [v1.len() + 5, v2.len() - 5, v2.len() - 1] {
        let torn = &v2[..cut];
        assert!(matches!(decode_region(torn), Err(SaveError::Corrupt(_))));
        let (rec, _, recovered) = decode_recover(torn).unwrap();
        assert!(recovered);
        assert_eq!(rec, base);
        let (repaired, did_compact) = append_or_compact(torn, &upd).unwrap();
        assert!(did_compact);
        let (final_entries, _) = decode_strict(&repaired).unwrap();
        assert_eq!(final_entries.len(), 2);
    }

    // 唯一帧的校验位翻转：严格解码和恢复都必须报错。
    let mut bad = v1.clone();
    let last = bad.len() - 1;
    bad[last] ^= 0x01;
    assert!(matches!(decode_region(&bad), Err(SaveError::Corrupt(_))));
    assert!(matches!(decode_recover(&bad), Err(SaveError::Corrupt(_))));

    // 数据载荷位翻转同样检出。
    let mut bad_payload = v1.clone();
    bad_payload[24] ^= 0x80;
    assert!(matches!(
        decode_region(&bad_payload),
        Err(SaveError::Corrupt(_))
    ));
}

#[test]
fn dual_read_v1_and_v2_for_regions_and_state_files() {
    let mut entries = BTreeMap::new();
    entries.insert(ChunkPos::new(0, 0, 0), enc(&make_chunk(1)));
    let v1 = encode_region_v1(&entries);
    let v2 = encode_region_v2(&entries);
    assert_eq!(decode_region(&v1).unwrap(), entries);
    assert_eq!(decode_region(&v2).unwrap(), entries);

    // v1 区域 + v2 增量补丁链合并读取。
    let mut patch = BTreeMap::new();
    patch.insert(ChunkPos::new(1, 0, 0), enc(&make_chunk(2)));
    let delta = encode_delta(&patch);
    let merged = decode_region_chain(Some(&v1), &[&delta]).unwrap();
    assert_eq!(merged.len(), 2);

    // 状态文件 v1（MWST）与 v2（MWS2）双读及篡改检测。
    let payload = b"state-payload-1210";
    let mut state_v1 = b"MWST".to_vec();
    state_v1.extend_from_slice(payload);
    state_v1.extend_from_slice(&fnv1a_32(&state_v1).to_le_bytes());
    assert_eq!(decode_state(&state_v1).unwrap(), payload);

    let mut state_v2 = encode_state_v2(payload);
    assert_eq!(decode_state(&state_v2).unwrap(), payload);
    state_v2[6] ^= 0x04;
    assert!(matches!(
        decode_state(&state_v2),
        Err(SaveError::Corrupt(_))
    ));
    let mut bad_tail = encode_state_v2(payload);
    *bad_tail.last_mut().unwrap() ^= 0xff;
    assert!(matches!(
        decode_state(&bad_tail),
        Err(SaveError::Corrupt(_))
    ));
    let mut bad_algo = encode_state_v2(payload);
    bad_algo[4] = 99;
    assert!(matches!(
        decode_state(&bad_algo),
        Err(SaveError::Version(99))
    ));
}
