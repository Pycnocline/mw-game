use mw_world::*;

fn lcg(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s >> 33
}

#[test]
fn coords_handle_negatives() {
    let p = BlockPos::new(-1, -16, 17);
    assert_eq!(p.chunk(), ChunkPos::new(-1, -1, 1));
    assert_eq!(p.local(), LocalPos::new(15, 0, 1));
    assert_eq!(p.chunk().origin().offset([15, 0, 1]), p);
    for i in [0, 1, 255, 4095] {
        assert_eq!(LocalPos::from_index(i).index(), i);
    }
}

#[test]
fn uniform_chunk_uses_no_data() {
    let c = Chunk::filled(BlockId(3));
    assert_eq!(c.heap_bytes(), 6);
    assert_eq!(c.get(LocalPos::new(5, 5, 5)), BlockId(3));
    assert!(Chunk::default().is_empty());
}

#[test]
fn matches_reference_across_palette_growth() {
    let mut c = Chunk::default();
    let mut reference = vec![AIR; CHUNK_VOLUME];
    let mut s = 7;
    for step in 0..20000 {
        let i = (lcg(&mut s) as usize) % CHUNK_VOLUME;
        // 方块种类随步数逐渐增多，覆盖 1、2、4、8、16 位宽。
        let kinds = 1 + (step / 80) as u64;
        let id = BlockId((lcg(&mut s) % kinds) as u16);
        let old = c.set(LocalPos::from_index(i), id);
        assert_eq!(old, reference[i]);
        reference[i] = id;
    }
    for (i, &want) in reference.iter().enumerate() {
        assert_eq!(c.get(LocalPos::from_index(i)), want);
    }
    let non_air = reference.iter().filter(|&&b| b != AIR).count();
    assert_eq!(c.non_air(), non_air);
    c.compact();
    for (i, &want) in reference.iter().enumerate() {
        assert_eq!(c.get(LocalPos::from_index(i)), want);
    }
}

#[test]
fn compact_returns_to_uniform() {
    let mut c = Chunk::default();
    let p = LocalPos::new(1, 2, 3);
    c.set(p, BlockId(9));
    let rev = c.revision();
    c.set(p, BlockId(9));
    assert_eq!(c.revision(), rev);
    c.set(p, AIR);
    c.compact();
    assert_eq!(c.heap_bytes(), 6);
    assert!(c.is_empty());
}
