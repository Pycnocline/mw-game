use mw_world::chunk::archive::{decode, encode, MAX_BYTES};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry, AIR, CHUNK_VOLUME};

const POS: ChunkPos = ChunkPos::new(-21, 7, 49);

fn registry(names: &[&str]) -> Registry {
    let mut r = Registry::new();
    for name in names {
        r.register(BlockDef::solid(name, 0)).unwrap();
    }
    r
}

#[test]
fn names_survive_reordering_and_merge_missing_blocks_into_air() {
    let r = registry(&["ore", "dust", "mud"]);
    let mut c = Chunk::default();
    for i in 0..CHUNK_VOLUME {
        c.set(LocalPos::from_index(i), BlockId((i % 4) as u32));
    }
    let bytes = encode(POS, &c, &r).unwrap();
    assert!(bytes.len() < CHUNK_VOLUME * 2 + 100);
    let other = registry(&["mud", "ore"]);
    let mut loaded = decode(&bytes, &other).unwrap();
    assert_eq!(loaded.pos, POS);
    assert_eq!(loaded.missing, ["dust"]);
    assert_eq!(loaded.chunk.revision(), 3072);
    assert_eq!(loaded.chunk.palette().len(), 3);
    for (i, (_, id)) in loaded.chunk.iter().enumerate() {
        assert_eq!(id.0, [0, 2, 0, 1][i % 4]);
    }
    loaded.chunk.set(LocalPos::from_index(1), AIR);
    assert_eq!(loaded.chunk.revision(), 3073);
    assert_eq!(loaded.chunk.non_air(), 2047);
}

#[test]
fn constant_and_sparse_chunks_are_small_and_lossless() {
    let r = registry(&["ore", "unused"]);
    let mut c = Chunk::filled(BlockId(1));
    let bytes = encode(POS, &c, &r).unwrap();
    assert!(bytes.len() < 64);
    assert_eq!(
        decode(&bytes, &r).unwrap().chunk.uniform(),
        Some(BlockId(1))
    );
    let pos = LocalPos::from_index(4095);
    c.set(pos, BlockId(2));
    c.set(pos, AIR);
    let bytes = encode(POS, &c, &r).unwrap();
    c.compact();
    assert_eq!(bytes, encode(POS, &c, &r).unwrap());
    assert_eq!(decode(&bytes, &r).unwrap().chunk, c);
}

// Independently constructed raw-index record, without the v2 writer.
fn raw_v1() -> Vec<u8> {
    let mut v = b"MWCH\x01".to_vec();
    for value in [-21i32, 7, 49] {
        v.extend(value.to_le_bytes());
    }
    v.extend(42u64.to_le_bytes());
    v.extend(b"\x02\x00\x08base:air\x03ore");
    v.extend([1, 0]);
    v.resize(v.len() + 2 * 4095, 0);
    v
}

#[test]
fn upgrades_v1_and_round_trips_v2() {
    let r = registry(&["rock", "ore"]);
    let old = raw_v1();
    let loaded = decode(&old, &r).unwrap();
    assert_eq!(loaded.pos, POS);
    assert_eq!(loaded.chunk.get(LocalPos::from_index(0)), BlockId(2));
    assert_eq!(loaded.chunk.non_air(), 1);
    assert_eq!(loaded.chunk.revision(), 42);
    let upgraded = encode(POS, &loaded.chunk, &r).unwrap();
    assert_eq!(&upgraded[..5], b"MWCH\x02");
    assert!(upgraded.len() < old.len() / 100);
    assert_eq!(decode(&upgraded, &r).unwrap().chunk, loaded.chunk);
}

#[test]
fn rejects_unknown_and_malformed_data() {
    let r = registry(&["ore"]);
    assert!(encode(POS, &Chunk::filled(BlockId(2)), &r).is_err());
    let mut v1 = raw_v1();
    *v1.last_mut().unwrap() = 1;
    assert!(decode(&v1, &r).is_err());
    let good = encode(POS, &Chunk::default(), &r).unwrap();
    for i in 0..good.len() {
        assert!(decode(&good[..i], &r).is_err());
        let mut flipped = good.clone();
        flipped[i] ^= 0x20;
        assert!(decode(&flipped, &r).is_err());
    }
    for mut v in [raw_v1(), good] {
        v.push(0);
        assert!(decode(&v, &r).is_err());
        v.resize(MAX_BYTES + 1, 0);
        assert!(decode(&v, &r).is_err());
    }
}

#[test]
fn coordinate_and_revision_limits_match_on_both_sides() {
    let r = registry(&["ore"]);
    for bad in [i32::MIN, i32::MAX, (i32::MAX >> 4) + 1, (i32::MIN >> 4) - 1] {
        let mut old = raw_v1();
        old[5..9].copy_from_slice(&bad.to_le_bytes());
        assert!(decode(&old, &r).is_err());
        assert!(encode(ChunkPos::new(0, bad, 0), &Chunk::default(), &r).is_err());
    }
    let mut old = raw_v1();
    old[17..25].copy_from_slice(&i64::MAX.to_le_bytes());
    let mut c = decode(&old, &r).unwrap().chunk;
    let boundary = ChunkPos::new(i32::MIN >> 4, 0, i32::MAX >> 4);
    let bytes = encode(boundary, &c, &r).unwrap();
    assert_eq!(decode(&bytes, &r).unwrap().pos, boundary);
    c.set(LocalPos::from_index(1), BlockId(1));
    assert!(encode(POS, &c, &r).is_err());
}

#[test]
fn packing_width_tracks_only_live_names_after_remapping() {
    let r = registry(&["rock", "ore"]);
    let mut c = Chunk::filled(BlockId(1));
    c.set(LocalPos::from_index(4095), BlockId(2));
    let saved = encode(POS, &c, &r).unwrap();
    let loaded = decode(&saved, &r).unwrap();
    assert_eq!(loaded.chunk, c);
    assert_eq!(loaded.chunk.heap_bytes(), c.heap_bytes());
}

#[test]
fn full_palette_with_high_ids_survives_a_registry_rebuild() {
    let mut r = Registry::new();
    let mut c = Chunk::default();
    for n in 1..=65536 {
        r.register(BlockDef::solid(&format!("rock_{n}"), 0))
            .unwrap();
    }
    for i in 0..CHUNK_VOLUME {
        c.set(LocalPos::from_index(i), BlockId(65536 - i as u32));
    }
    let saved = encode(POS, &c, &r).unwrap();
    let imported = decode(&saved, &r).unwrap();
    assert!(imported.chunk.iter().eq(c.iter()));
    assert_eq!(imported.chunk.palette().len(), CHUNK_VOLUME);
    let reduced = registry(&["rock_65536"]);
    let recovered = decode(&saved, &reduced).unwrap();
    assert_eq!(recovered.missing.len(), CHUNK_VOLUME - 1);
    assert_eq!(recovered.chunk.non_air(), 1);
    assert!(recovered.chunk.heap_bytes() < 600);
}
