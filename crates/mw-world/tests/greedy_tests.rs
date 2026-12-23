use std::collections::BTreeMap;

use mw_world::*;

const STONE: BlockId = BlockId(1);
const LAMP: BlockId = BlockId(2);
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

fn world_with(f: impl Fn(&mut World)) -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            for y in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    f(&mut w);
    FloodLight.update(&mut w, &registry());
    w
}

type Attr = (u32, u8, u8, u8, u8);

/// 把网格拆成单格面：键为（面，面内格的最小角），值为四个顶点的属性。
fn unit_cells(m: &MeshData) -> BTreeMap<(u8, [i32; 3]), Vec<Attr>> {
    let mut out = BTreeMap::new();
    for q in m.vertices.chunks(4) {
        let attrs: Vec<Attr> = q
            .iter()
            .map(|v| (v.texture, v.flags, v.ao, v.sky_light, v.block_light))
            .collect();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in q {
            for a in 0..3 {
                lo[a] = lo[a].min(v.pos[a]);
                hi[a] = hi[a].max(v.pos[a]);
            }
        }
        let size: Vec<i32> = (0..3).map(|a| (hi[a] - lo[a]) as i32).collect();
        let merged = size.iter().filter(|&&s| s > 1).count() > 0;
        if merged {
            assert!(
                attrs
                    .iter()
                    .all(|a| a.2 == attrs[0].2 && a.3 == attrs[0].3 && a.4 == attrs[0].4),
                "合并面必须四角一致"
            );
        }
        for dx in 0..size[0].max(1) {
            for dy in 0..size[1].max(1) {
                for dz in 0..size[2].max(1) {
                    let key = (
                        q[0].face,
                        [lo[0] as i32 + dx, lo[1] as i32 + dy, lo[2] as i32 + dz],
                    );
                    assert!(
                        out.insert(key, attrs.clone()).is_none(),
                        "同一格的面重复输出"
                    );
                }
            }
        }
    }
    out
}

#[test]
fn flat_floor_merges_into_few_quads() {
    let r = registry();
    let w = world_with(|w| {
        for x in 0..16 {
            for z in 0..16 {
                w.set_block(BlockPos::new(x, 0, z), STONE);
            }
        }
    });
    let m = GreedyMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque;
    // 上表面整片天光一致，合并为一个 16×16。
    let top: Vec<_> = m.vertices.chunks(4).filter(|q| q[0].face == 2).collect();
    assert_eq!(top.len(), 1);
    assert_eq!(top[0][2].uv, [16.0, 16.0]);
    // 下表面在平台下方天光随距离变暗，不同光照的面不能合并。
    let bottom = m.vertices.chunks(4).filter(|q| q[0].face == 3).count();
    assert!(bottom > 1);
    let cull = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque;
    assert_eq!(cull.vertices.len() / 4, 256 * 2 + 64);
}

#[test]
fn greedy_covers_exactly_the_same_cells_as_face_cull() {
    compare(true);
}

#[test]
fn greedy_without_lamps_uses_fewer_vertices() {
    compare(false);
}

fn compare(lamps: bool) {
    let r = registry();
    let mut s = 5u64;
    let mut edits = Vec::new();
    for _ in 0..900 {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let h = s >> 33;
        let pos = BlockPos::new(
            coord((h % 16) as i32),
            coord(((h / 16) % 8) as i32),
            coord(((h / 128) % 16) as i32),
        );
        let b = match h % 11 {
            0 if lamps => LAMP,
            0 => AIR,
            1 | 2 => WATER,
            3..=8 => STONE,
            _ => AIR,
        };
        edits.push((pos, b));
    }
    // 下半部分铺满石头，使大片相同的面出现。
    let w = world_with(|w| {
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..4 {
                    w.set_block(BlockPos::new(x, y, z), STONE);
                }
            }
        }
        edits.iter().for_each(|&(p, b)| {
            w.set_block(p, b);
        });
    });
    let c = ChunkPos::new(0, 0, 0);
    let (cull, greedy) = (FaceCullMesher.mesh(&w, &r, c), GreedyMesher.mesh(&w, &r, c));
    assert_eq!(unit_cells(&cull.opaque), unit_cells(&greedy.opaque));
    assert_eq!(
        unit_cells(&cull.translucent),
        unit_cells(&greedy.translucent)
    );
    for tri in greedy.opaque.indices.chunks(3) {
        let p: Vec<[f32; 3]> = tri
            .iter()
            .map(|&i| greedy.opaque.vertices[i as usize].pos)
            .collect();
        let f = Face::ALL[greedy.opaque.vertices[tri[0] as usize].face as usize].normal();
        let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let cr = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        assert!(cr[0] * f[0] as f32 + cr[1] * f[1] as f32 + cr[2] * f[2] as f32 > 0.0);
    }
}
