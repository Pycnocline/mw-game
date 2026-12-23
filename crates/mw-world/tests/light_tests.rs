use mw_world::*;

const STONE: BlockId = BlockId(1);
const TORCH: BlockId = BlockId(2);
const WATER: BlockId = BlockId(3);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        opaque: false,
        emission: 14,
        ..BlockDef::solid("base:lamp", 2)
    })
    .unwrap();
    r.register(BlockDef {
        opaque: false,
        solid: false,
        liquid: true,
        translucent: true,
        ..BlockDef::solid("base:water", 3)
    })
    .unwrap();
    r
}

/// 空世界，x、z 为 -1..=1 区块，y 为 -1..=1 区块。
fn empty_world() -> World {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    w
}

fn level(w: &World, x: i32, y: i32, z: i32) -> Light {
    w.light(BlockPos::new(coord(x), coord(y), coord(z)))
}

#[test]
fn open_sky_is_full_everywhere() {
    let (r, mut w) = (registry(), empty_world());
    FloodLight.update(&mut w, &r);
    assert_eq!(level(&w, 5, 5, 5), Light { sky: 15, block: 0 });
    assert_eq!(level(&w, -15, -15, 7).sky, 15);
}

#[test]
fn lamp_falls_off_by_one_per_block_across_chunks() {
    let (r, mut w) = (registry(), empty_world());
    w.set_block(BlockPos::new(0, 0, 0), TORCH);
    FloodLight.update(&mut w, &r);
    assert_eq!(level(&w, 0, 0, 0).block, 14);
    assert_eq!(level(&w, 5, 0, 0).block, 9);
    assert_eq!(level(&w, 14, 0, 0).block, 0);
    // 曼哈顿距离衰减，跨过区块边界保持连续。
    assert_eq!(level(&w, -1, 0, 0).block, 13);
    assert_eq!(level(&w, -3, 4, -2).block, 5);
    assert_eq!(level(&w, 13, 0, 0).block, 1);
}

#[test]
fn roof_blocks_sky_and_light_leaks_in_sideways() {
    let (r, mut w) = (registry(), empty_world());
    for x in 0..10 {
        for z in 0..10 {
            w.set_block(BlockPos::new(x, 10, z), STONE);
        }
    }
    FloodLight.update(&mut w, &r);
    // 屋顶下方：边缘一格从外侧得到 14，向内逐格减一，中心最暗。
    assert_eq!(level(&w, 0, 5, 5).sky, 14);
    assert_eq!(level(&w, 4, 5, 4).sky, 10);
    assert_eq!(level(&w, 20, 5, 5).sky, 15);
    // 拆掉屋顶一格，下方整列恢复满天光且贯穿区块。
    w.set_block(BlockPos::new(5, 10, 5), AIR);
    FloodLight.update(&mut w, &r);
    assert_eq!(level(&w, 5, 9, 5).sky, 15);
    assert_eq!(level(&w, 5, -10, 5).sky, 15);
}

#[test]
fn removing_and_placing_blocks_updates_light() {
    let (r, mut w) = (registry(), empty_world());
    w.set_block(BlockPos::new(0, 0, 0), TORCH);
    w.set_block(BlockPos::new(1, 0, 0), STONE);
    FloodLight.update(&mut w, &r);
    // 右侧被石头挡住，只能绕行：(2,0,0) 经 (1,1,0) 走 4 步 → 10。
    assert_eq!(level(&w, 1, 0, 0).block, 0);
    assert_eq!(level(&w, 2, 0, 0).block, 10);
    w.set_block(BlockPos::new(1, 0, 0), AIR);
    FloodLight.update(&mut w, &r);
    assert_eq!(level(&w, 2, 0, 0).block, 12);
    w.set_block(BlockPos::new(0, 0, 0), AIR);
    FloodLight.update(&mut w, &r);
    assert_eq!(level(&w, 2, 0, 0).block, 0);
}

/// 乱序编辑后的增量结果必须与整体重算一致。
#[test]
fn incremental_matches_full_recompute() {
    let r = registry();
    let mut edits = Vec::new();
    let mut s = 99u64;
    for _ in 0..60 {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let h = s >> 33;
        let pos = BlockPos::new(
            coord((h % 40) as i32 - 20),
            coord(((h / 40) % 30) as i32 - 10),
            coord(((h / 1200) % 40) as i32 - 20),
        );
        edits.push((pos, [AIR, STONE, TORCH][(h % 3) as usize]));
    }
    let mut inc = empty_world();
    FloodLight.update(&mut inc, &r);
    for chunk in edits.chunks(7) {
        chunk.iter().for_each(|&(p, b)| {
            inc.set_block(p, b);
        });
        FloodLight.update(&mut inc, &r);
    }
    let mut full = empty_world();
    edits.iter().for_each(|&(p, b)| {
        full.set_block(p, b);
    });
    FloodLight.update(&mut full, &r);
    for c in full.loaded().collect::<Vec<_>>() {
        assert_eq!(inc.light_chunk(c), full.light_chunk(c), "区块 {c:?}");
    }
}

#[test]
fn mesh_carries_light_flags_and_translucent_group() {
    let (r, mut w) = (registry(), empty_world());
    w.set_block(BlockPos::new(3, 3, 3), TORCH);
    w.set_block(BlockPos::new(6, 3, 3), STONE);
    w.set_block(BlockPos::new(8, 3, 3), WATER);
    w.set_block(BlockPos::new(9, 3, 3), WATER);
    FloodLight.update(&mut w, &r);
    let m = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0));
    // 石头、灯各 6 面；两块水相邻，共 10 面。
    assert_eq!(m.opaque.vertices.len() / 4, 12);
    assert_eq!(m.translucent.vertices.len() / 4, 10);
    let lamp = m
        .opaque
        .vertices
        .iter()
        .find(|v| v.flags & FLAG_EMISSIVE != 0)
        .unwrap();
    assert!(lamp.block_light > 200 && lamp.sky_light > 200);
    let stone_side = m
        .opaque
        .vertices
        .iter()
        .find(|v| v.flags == 0 && v.pos[0] == 6.0 && v.face == 1)
        .unwrap();
    assert!(stone_side.block_light > 0 && stone_side.block_light < lamp.block_light);
    let surfaces = m
        .translucent
        .vertices
        .iter()
        .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0)
        .count();
    assert_eq!(surfaces, 8);
}
