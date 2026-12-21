//! 区块收拢与光照按行去重：往返逐格一致，写入时自动展开，不影响比较、存档编码与修订号。

use mw_world::*;

/// `kinds` 种方块。`regular` 为真时同一行内容重复很多，能收拢；否则接近随机。
fn chunk(kinds: u32, regular: bool) -> Chunk {
    let mut c = Chunk::default();
    let mut seed = kinds.wrapping_mul(7919) + 1;
    for i in 0..CHUNK_VOLUME {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let pick = if regular {
            i as u32 / 16 % 24
        } else {
            seed >> 8
        };
        c.set(LocalPos::from_index(i), BlockId(pick % kinds));
    }
    c
}

fn cells(c: &Chunk) -> Vec<BlockId> {
    c.iter().map(|(_, id)| id).collect()
}

#[test]
fn condensing_keeps_every_cell_at_every_bit_width() {
    for kinds in [2, 4, 16, 200, 1000] {
        for regular in [true, false] {
            let plain = chunk(kinds, regular);
            let mut small = plain.clone();
            let changed = small.condense();
            assert_eq!(changed, small.is_condensed());
            assert_eq!(cells(&small), cells(&plain), "{kinds} 种方块");
            assert_eq!(small, plain, "存法不同也相等");
            assert_eq!(small.revision(), plain.revision());
            assert!(small.heap_bytes() <= plain.heap_bytes());
            assert_eq!(changed, small.heap_bytes() < plain.heap_bytes());
            assert!(!small.condense(), "再收拢一次没有变化");
        }
    }
    let mut small = chunk(16, true);
    let before = small.heap_bytes();
    assert!(small.condense() && small.heap_bytes() * 3 < before);
}

#[test]
fn writing_a_condensed_chunk_expands_it_and_matches_the_plain_one() {
    let mut plain = chunk(16, true);
    let mut small = plain.clone();
    small.condense();
    // 写入相同方块不展开；新方块让位宽从 4 升到 8。
    let p = LocalPos::new(3, 4, 5);
    small.set(p, small.get(p));
    assert!(small.is_condensed());
    for (n, id) in [(0, 1), (77, 90), (4095, 2)] {
        let at = LocalPos::from_index(n);
        assert_eq!(small.set(at, BlockId(id)), plain.set(at, BlockId(id)));
        assert_eq!(small, plain);
        small.condense();
    }
    let merge = |id: BlockId| BlockId(id.0 / 2);
    small.remap_blocks(merge);
    plain.remap_blocks(merge);
    assert_eq!(cells(&small), cells(&plain));
    small.compact();
    plain.compact();
    assert_eq!(small, plain);
}

#[test]
fn the_world_condenses_idle_chunks_and_expands_edited_ones() {
    let pos = ChunkPos::new(0, 0, 0);
    let mut w = World::new();
    w.insert_chunk(pos, chunk(16, true));
    assert!(w.chunk(pos).unwrap().is_condensed(), "放入时收拢");
    let shared = World::from_shared(w.share_around(pos, 0));
    let at = BlockPos::new(1, 2, 3);
    let old = w.set_block(at, BlockId(40)).unwrap();
    assert!(!w.chunk(pos).unwrap().is_condensed(), "写入时展开");
    assert_eq!(shared.block(at), Some(old), "已共享出去的那份不变");
    assert_eq!(w.take_modified(), vec![pos]);
    assert!(w.chunk(pos).unwrap().is_condensed(), "取走改动后重新收拢");
    assert_eq!(w.block(at), Some(BlockId(40)));
    assert!(w.take_modified().is_empty() && !w.is_modified(pos));
}

#[test]
fn light_rows_read_back_every_cell() {
    let pos = ChunkPos::new(0, 0, 0);
    let mut seed = 5u32;
    for kinds in [1usize, 2, 60, 256] {
        let mut data: LightData = Box::new([0; CHUNK_VOLUME]);
        for (i, v) in data.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let row = i / 16 % kinds;
            *v = match kinds {
                256 => (seed >> 11) as u8,
                _ => (row * 7 + i % 16) as u8,
            };
        }
        let mut w = World::new();
        w.insert_chunk(pos, Chunk::default());
        w.set_light_chunk(pos, data.clone());
        let rev = w.light_revision(pos);
        w.set_light_chunk(pos, data.clone());
        assert_eq!(w.light_revision(pos), rev, "内容没变不换修订号");
        let rows = w.light_chunk(pos).unwrap();
        assert!(rows.iter().eq(data.iter()));
        assert!((0..CHUNK_VOLUME).all(|i| rows[i] == data[i]));
        assert!(rows.heap_bytes() <= 256 + CHUNK_VOLUME);
        data[4095] ^= 1;
        w.set_light_chunk(pos, data);
        assert_ne!(w.light_revision(pos), rev);
    }
}
