mod common;
use common::*;
use mw_wire::*;
use mw_world::{BlockId, Chunk, LocalPos, Registry, AIR};
fn packet(chunk: &Chunk) -> Vec<u8> {
    seal(1, Kind::ChunkFull, &encode_full(P, 0, chunk, &wire))
}

#[test]
fn crc_version_and_air() {
    assert_eq!(crc32(b"123456789"), 0xcbf43926);
    assert_eq!(negotiate(&[2, 1, 5], &[5, 3, 2]), Some(5));
    assert_eq!(negotiate(&[1], &[2]), None);
    let frame = packet(&Chunk::filled(AIR));
    assert_eq!(
        frame,
        [0x4d, 0x57, 1, 0, 1, 6, 0, 0, 0, 0, 1, 0, 0x0d, 0xd7, 0x3f, 0xdd]
    );
    let (v, k, b) = open(&frame).unwrap();
    assert_eq!((v, k), (1, Kind::ChunkFull));
    assert_eq!(
        decode_full(b, 1, &ids()).unwrap().chunk.uniform(),
        Some(AIR)
    );
}

#[test]
fn canonical_half_stone() {
    let mut c = Chunk::default();
    for i in 0..2048 {
        c.set(LocalPos::from_index(i), BlockId(1));
    }
    let frame = packet(&c);
    assert_eq!(frame.len(), 531);
    let b = open(&frame).unwrap().2;
    assert_eq!(b.len(), 520);
    assert_eq!(&b[4..8], &[2, 1, 0, 1]);
    assert!(b[8..264].iter().all(|&v| v == 0));
    assert!(b[264..].iter().all(|&v| v == 255));
    c.set(LocalPos::from_index(10), BlockId(55));
    c.set(LocalPos::from_index(10), BlockId(1));
    assert_eq!(frame, packet(&c));
}

#[test]
fn two_runs_and_choose_smaller() {
    let c = Chunk::default();
    let mut n = c.clone();
    for i in 5..8 {
        n.set(LocalPos::from_index(i), BlockId(3));
    }
    n.set(LocalPos::from_index(4095), BlockId(9));
    assert_eq!(
        diff(&c, &n, &wire),
        vec![
            Run {
                start: 5,
                len: 3,
                block: 3
            },
            Run {
                start: 4095,
                len: 1,
                block: 9
            }
        ]
    );
    let frame = choose(&c, &n, P, 10, 12, &wire);
    assert_eq!(
        frame,
        [
            0x4d, 0x57, 1, 0, 3, 13, 0, 0, 0, 10, 12, 2, 5, 3, 3, 0xf7, 0x1f, 1, 9, 0xca, 0x42,
            0x39, 0xb8
        ]
    );
    assert_eq!(packet(&n).len(), 1044);
    assert_eq!(
        decode_delta(open(&frame).unwrap().2, 10).unwrap().runs,
        diff(&c, &n, &wire)
    );
    for i in 0..3000 {
        n.set(LocalPos::from_index(i), BlockId(1 + (i % 2) as u32));
    }
    assert_eq!(
        open(&choose(&c, &n, P, 10, 12, &wire)).unwrap().1,
        Kind::ChunkFull
    );
}

#[test]
fn table_gap_and_missing() {
    let mut table = SessionTable::default();
    let mut u = TableUpdate {
        base_len: 0,
        names: vec!["air".into(), "x".into(), "y".into()],
    };
    let f = seal(1, Kind::Table, &encode_table(&u));
    assert_eq!(open(&f).unwrap().1, Kind::Table);
    let decoded = decode_table(open(&f).unwrap().2).unwrap();
    assert_eq!(decoded, u);
    table.apply(&decoded).unwrap();
    u.base_len = 5;
    u.names = vec!["a".into(), "b".into()];
    assert_eq!(
        table.apply(&u),
        Err(WireError::TableGap { have: 3, base: 5 })
    );
    assert_eq!(table.len(), 3);
    u.base_len = 3;
    table.apply(&u).unwrap();
    assert_eq!(table.len(), 5);
    let map = table.remap_to(&Registry::new());
    assert_eq!(map.missing().len(), 4);
    let bytes = encode_full(P, 9, &Chunk::filled(BlockId(4)), &wire);
    assert_eq!(
        decode_full(&bytes, 5, &map),
        Err(WireError::UnknownBlock(4))
    );
    assert_eq!(decode_full(&bytes, 4, &map), Err(WireError::BadPalette));
    // 名称表里有本机不认识的方块，但这个区块没用到，照常读出。
    let empty = encode_full(P, 9, &Chunk::default(), &wire);
    let chunk = decode_full(&empty, 5, &map).unwrap().chunk;
    assert_eq!(chunk.uniform(), Some(AIR));
}

#[test]
fn envelope_integrity() {
    use WireError::*;
    let f = packet(&Chunk::default());
    for i in 0..f.len() {
        assert!(matches!(open(&f[..i]), Err(Truncated | BadMagic)));
        for bit in 0..8 {
            let mut b = f.clone();
            b[i] ^= 1 << bit;
            assert!(
                matches!(
                    open(&b),
                    Err(BadCrc | BadMagic | BadVersion(_) | BadKind(_))
                ),
                "{i}:{bit}"
            );
        }
    }
    assert!(matches!(
        open(&[77, 87, 1, 0, 4, 129, 128, 64]),
        Err(TooLarge(_))
    ));
    assert!(matches!(
        try_seal(1, Kind::Request, &vec![0; MAX_FRAME]),
        Err(TooLarge(_))
    ));
    let exact = try_seal(1, Kind::Request, &vec![0; MAX_FRAME - 12]).unwrap();
    assert_eq!(exact.len(), MAX_FRAME);
    assert_eq!(open(&exact).unwrap().2.len(), MAX_FRAME - 12);
}

#[test]
fn entity_ops_and_invalid_revisions() {
    use EntityOp::*;
    let mut d = EntityDelta {
        base_rev: 10,
        new_rev: 12,
        ops: vec![
            Spawn {
                id: 7,
                kind: 2,
                pos: [64, 128, -64],
                data: vec![],
            },
            Move {
                id: 7,
                pos: [65, 128, -64],
            },
            Data {
                id: 7,
                data: vec![1, 2, 3],
            },
            Move {
                id: u64::MAX,
                pos: [i32::MIN, 0, i32::MAX],
            },
            Despawn { id: 7 },
        ],
    };
    assert_eq!(decode_entities(&encode_entities(&d)), Ok(d.clone()));
    for new in [10, 9] {
        d.new_rev = new;
        assert_eq!(
            decode_entities(&encode_entities(&d)),
            Err(WireError::BadRun)
        );
        assert_eq!(
            decode_delta(&[0, 0, 0, 10, new as u8, 0], 1),
            Err(WireError::BadRun)
        );
    }
}
