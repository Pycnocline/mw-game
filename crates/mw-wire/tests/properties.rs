mod common;
use common::*;
use mw_wire::*;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, CHUNK_VOLUME};

fn next(s: &mut u64) -> u32 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s as u32
}

#[test]
fn all_widths_and_random_edits() {
    let mut rng = 42;
    let map = ids();
    for kinds in [1, 2, 3, 4, 5, 16, 17, 255, 256, 257, 300] {
        let mut c = Chunk::default();
        let pos = ChunkPos::new(i32::MIN, -7, i32::MAX);
        for i in 0..CHUNK_VOLUME {
            let b = if i < kinds as usize || kinds == 2 {
                i as u32 % kinds
            } else {
                next(&mut rng) % kinds
            };
            c.set(LocalPos::from_index(i), BlockId(b));
        }
        let bytes = encode_full(pos, u64::MAX - 1, &c, &wire);
        let mut full = decode_full(&bytes, 300, &map).unwrap();
        assert_eq!(full.pos, pos);
        assert_eq!(full.rev, u64::MAX - 1);
        assert!(full.chunk.iter().eq(c.iter()));
        let mut rebuilt = Chunk::filled(BlockId(300));
        for i in (0..CHUNK_VOLUME).rev() {
            let p = LocalPos::from_index(i);
            rebuilt.set(p, c.get(p));
        }
        assert_eq!(bytes, encode_full(pos, full.rev, &rebuilt, &wire));
        for _ in 0..100 {
            let i = next(&mut rng) as usize % CHUNK_VOLUME;
            rebuilt.set(LocalPos::from_index(i), BlockId(next(&mut rng) % 300));
        }
        let d = ChunkDelta {
            pos,
            base_rev: full.rev,
            new_rev: u64::MAX,
            runs: diff(&c, &rebuilt, &wire),
        };
        let clean = decode_delta(&encode_delta(&d), 300).unwrap();
        assert_eq!(clean, d);
        apply_delta(&mut full.chunk, &clean, &map);
        assert!(full.chunk.iter().eq(rebuilt.iter()));
    }
}

#[test]
fn malformed_varints_and_spans() {
    for mal in [
        vec![0, 0, 0, 1, 2, 1, 0, 0, 1],
        vec![0, 0, 0, 1, 2, 1, 255, 31, 2, 1],
    ] {
        assert_eq!(decode_delta(&mal, 10), Err(WireError::BadRun));
    }
    assert_eq!(
        decode_delta(&[0, 0, 0, 1, 2, 1, 0, 1, 2], 2),
        Err(WireError::BadPalette)
    );
    let mut long = vec![255; 9];
    long.push(2);
    assert_eq!(decode_entities(&long), Err(WireError::BadVarint));
    assert_eq!(
        decode_full(&[0, 0, 0, 1, 0], 10, &ids()),
        Err(WireError::BadPalette)
    );
    assert_eq!(
        decode_full(&[0, 0, 0, 1, 2, 1, 1], 10, &ids()),
        Err(WireError::BadPalette)
    );
    assert_eq!(
        decode_full(&[0, 0, 0, 1, 2, 1, 2, 2], 10, &ids()),
        Err(WireError::BadPalette)
    );
}

#[test]
fn arbitrary_and_mutated_payloads() {
    let map = ids();
    let mut rng = 7;
    let mut c = Chunk::default();
    c.set(LocalPos::from_index(30), BlockId(260));
    let full = encode_full(P, 4, &c, &wire);
    let run = encode_delta(&ChunkDelta {
        pos: P,
        base_rev: 3,
        new_rev: 4,
        runs: diff(&Chunk::default(), &c, &wire),
    });
    let table = encode_table(&TableUpdate {
        base_len: 0,
        names: vec!["air".into(), "base:test".into()],
    });
    let entities = encode_entities(&EntityDelta {
        base_rev: 1,
        new_rev: 2,
        ops: vec![EntityOp::Data {
            id: 1,
            data: vec![1, 2, 3],
        }],
    });
    let decode = |b: &[u8]| {
        let _ = open(b);
        let _ = decode_full(b, 301, &map);
        let _ = decode_delta(b, 301);
        let _ = decode_entities(b);
        let _ = decode_table(b);
    };
    for bytes in [full, run, table, entities] {
        for i in 0..bytes.len() {
            let mut b = bytes.clone();
            b[i] ^= 255;
            decode(&b);
        }
    }
    for _ in 0..5000 {
        let b: Vec<u8> = (0..next(&mut rng) % 100)
            .map(|_| next(&mut rng) as u8)
            .collect();
        decode(&b);
    }
}
