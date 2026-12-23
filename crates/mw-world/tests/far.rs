//! 离原点最远的地方和原点附近一样：同一场景搬过去，方块、光照、网格、存档都不变。

use mw_world::*;

const LAMP: BlockId = BlockId(2);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let lamp = BlockDef {
        emission: 14,
        emission_color: [255, 160, 90],
        ..BlockDef::solid("base:lamp", 2)
    };
    r.register(lamp).unwrap();
    let leaves = BlockDef::solid("base:leaves", 3);
    r.register(leaves).unwrap();
    r
}

/// 贴着边界、落在 32 位两侧的区块。每根水平轴都取正负。
fn places() -> Vec<ChunkPos> {
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / 16 - 40;
    let past = Coord::try_from((1i64 << 27) + 40).unwrap();
    let mut far = vec![edge];
    if past < edge {
        far.extend([past, past - 80]);
    }
    let both = far.into_iter().flat_map(|v| [(v, -v), (-v, v), (-v, 3)]);
    both.map(|(x, z)| ChunkPos::new(x, 2, z)).collect()
}

/// 以 `home` 为中心的 3×3×3 区块：起伏的石地面，一盏灯，几处空洞。
fn scene(home: ChunkPos, r: &Registry) -> World {
    let mut w = World::new();
    for c in home.neighbors26().into_iter().chain([home]) {
        let d = delta3([c.x, c.y, c.z], [home.x, home.y, home.z]);
        let mut chunk = Chunk::default();
        for i in 0..CHUNK_VOLUME {
            let l = LocalPos::from_index(i);
            let at = [l.x, l.y, l.z].map(i32::from);
            let [x, y, z] = [0, 1, 2].map(|a| at[a] + d[a] * 16);
            if y < 6 + (x * 5 + z * 3).rem_euclid(4) && (x + y * 3 + z).rem_euclid(9) != 0 {
                chunk.set(l, BlockId(1 + 2 * u32::from((x ^ z) & 7 == 0)));
            }
        }
        w.insert_chunk(c, chunk);
    }
    w.set_block_with(home.origin().offset([8, 11, 8]), LAMP, r);
    FloodLight.update(&mut w, r);
    w
}

#[test]
fn a_far_scene_looks_like_the_same_scene_near_the_origin() {
    let r = registry();
    let near_home = ChunkPos::new(-1, 2, 0);
    let near = scene(near_home, &r);
    for home in places() {
        let far = scene(home, &r);
        for d in [[8, 12, 8], [0, 15, 3], [-7, 20, 22], [31, 31, -16]] {
            let (a, b) = (near_home.origin().offset(d), home.origin().offset(d));
            assert_eq!(near.block(a), far.block(b), "{home:?} {d:?}");
            assert_eq!(near.light(a), far.light(b), "{home:?} {d:?}");
        }
        let mesh = |w: &World, c| {
            [&GreedyMesher as &dyn ChunkMesher, &LodMesher::new(4)].map(|m| m.mesh(w, &r, c))
        };
        assert_eq!(mesh(&near, near_home), mesh(&far, home), "{home:?}");
    }
}

#[test]
fn a_far_chunk_keeps_its_place_in_an_archive() {
    let r = registry();
    for home in places() {
        let w = scene(home, &r);
        let bytes = chunk::archive::encode(home, w.chunk(home).unwrap(), &r).unwrap();
        let back = chunk::archive::decode(&bytes, &r).unwrap();
        assert_eq!(back.pos, home);
        assert_eq!(home.origin().chunk(), home);
    }
}

#[test]
fn loading_around_a_far_player_takes_the_nearest_chunks_first() {
    let loader = ChunkLoader::new(3, 1);
    for home in places() {
        let mut w = World::new();
        w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        let plan = loader.plan(&w, home.origin());
        assert_eq!(plan.load[0], home);
        assert_eq!(plan.unload, [ChunkPos::new(0, 0, 0)]);
        assert_eq!(
            plan.load.len(),
            loader
                .plan(&World::new(), BlockPos::new(0, 0, 0))
                .load
                .len()
        );
    }
}

#[test]
fn scattered_patterns_do_not_repeat_every_32_bits() {
    assert_eq!(hash_bits(-7), -7i32 as u32);
    if let Some(far) = 7i64
        .checked_add(1 << 32)
        .and_then(|v| Coord::try_from(v).ok())
    {
        assert_ne!(hash_bits(far), hash_bits(7));
    }
}
