//! 粗网格的取光：细柱子被省掉之后，它盖住的地面不能是黑的。

use mw_world::*;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

const STONE: BlockId = BlockId(1);

/// 一片八格厚的平地，加上 `extra` 里的方块。
fn world(extra: &[[i32; 3]]) -> World {
    let mut w = World::new();
    for (x, y, z) in
        (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z))))
    {
        w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
    }
    for (x, z) in (-16..32).flat_map(|x| (-16..32).map(move |z| (x, z))) {
        for y in 0..8 {
            w.set_block(BlockPos::new(x, y, z), STONE);
        }
    }
    for p in extra {
        w.set_block(BlockPos::new(coord(p[0]), coord(p[1]), coord(p[2])), STONE);
    }
    FloodLight.update(&mut w, &registry());
    w
}

/// 地面（高 8 格、朝上）各顶点的天光。
fn ground_sky(w: &World, step: i32) -> Vec<u8> {
    let m = LodMesher::new(step).mesh(w, &registry(), ChunkPos::new(0, 0, 0));
    let ground = |v: &&Vertex| v.face == Face::PosY as u8 && v.pos[1] == 8.;
    m.opaque
        .vertices
        .iter()
        .filter(ground)
        .map(|v| v.sky_light)
        .collect()
}

#[test]
fn ground_under_a_dropped_post_keeps_its_daylight() {
    // 两根柱子各立在步长 2 和步长 4 的取光点上；高的那根占满整个粗格的高度。
    let posts = [
        [5, 8, 5],
        [10, 8, 10],
        [10, 9, 10],
        [10, 10, 10],
        [10, 11, 10],
    ];
    let w = world(&posts);
    for step in [2, 4] {
        let sky = ground_sky(&w, step);
        assert!(!sky.is_empty());
        assert!(sky.iter().all(|&s| s == 255), "步长 {step}：{sky:?}");
    }
}

#[test]
fn a_roofed_room_stays_dark() {
    // 屋顶和四壁封死的空腔：取光点被柱子占住时，换一格取到的仍是黑的。
    let mut shell = vec![[6, 8, 6], [6, 9, 6], [6, 10, 6], [6, 11, 6]];
    for (x, z) in (3..13).flat_map(|x| (3..13).map(move |z| (x, z))) {
        shell.push([x, 12, z]);
        if x == 3 || x == 12 || z == 3 || z == 12 {
            shell.extend((8..12).map(|y| [x, y, z]));
        }
    }
    let w = world(&shell);
    let m = LodMesher::new(4).mesh(&w, &registry(), ChunkPos::new(0, 0, 0));
    let inside = |v: &&Vertex| v.face == Face::PosY as u8 && v.pos[1] == 8. && v.sky_light < 255;
    let dark: Vec<u8> = m
        .opaque
        .vertices
        .iter()
        .filter(inside)
        .map(|v| v.sky_light)
        .collect();
    assert!(!dark.is_empty() && dark.iter().all(|&s| s == 0), "{dark:?}");
}
