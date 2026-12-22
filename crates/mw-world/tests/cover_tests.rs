//! 装饰草与两格高植物的网格：疏密、档位、让位和坐标上的档位编码。

use mw_world::*;
use std::collections::BTreeSet;

const SHEET: u32 = 50;
const HIGH: u32 = 60;
const SUITED: u32 = 70;

fn setup() -> (Registry, World) {
    let mut r = Registry::new();
    let mut turf = BlockDef::solid("base:turf", 1);
    turf.finish.cover = Some(Cover {
        texture: SHEET,
        amount: 216,
        high: Some(SUITED),
    });
    let turf = r.register(turf).unwrap();
    r.register(BlockDef::solid("base:stone", 2)).unwrap();
    let mut reed = BlockDef {
        solid: false,
        opaque: false,
        waving: true,
        shape: Shape::Cross(Aabb::new([4, 0, 4], [28, 32, 28])),
        ..BlockDef::solid("base:reed", 3)
    };
    reed.finish.tall = Some(Tall {
        texture: HIGH,
        suits_ground: true,
        height: 32,
    });
    r.register(reed).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 3, z), turf);
        }
    }
    (r, w)
}

fn mesh(r: &Registry, w: &World, cover: u8) -> MeshData {
    let detail = MeshDetail {
        bushy_leaves: false,
        cover,
    };
    let chunk = ChunkPos::new(0, 0, 0);
    let fine = FaceCullMesher.mesh_detail(w, r, chunk, detail);
    assert!(fine.translucent.is_empty());
    fine.opaque
}

/// 用 `texture` 的面片，每片一项：四个顶点按位比较。
fn cards(m: &MeshData, texture: u32) -> BTreeSet<Vec<u32>> {
    m.vertices
        .chunks(4)
        .filter(|q| q[0].texture == texture)
        .map(|q| {
            q.iter()
                .flat_map(|v| v.pos.into_iter().chain(v.uv).map(f32::to_bits))
                .collect()
        })
        .collect()
}

#[test]
fn each_level_keeps_part_of_the_next_and_off_draws_nothing() {
    let (r, w) = setup();
    let level = |l| cards(&mesh(&r, &w, l), SHEET);
    assert!(level(0).is_empty());
    let (few, some, all) = (level(1), level(2), level(3));
    assert!(few.is_subset(&some) && some.is_subset(&all));
    assert!(few.len() * 3 < some.len() * 2 && some.len() < all.len());
    // 一个区块 256 格地面，每格至多三片；丛与丛之间要露出草坪。
    assert!((128..=600).contains(&all.len()), "{}", all.len());
    assert_eq!(all, level(3), "重建结果不变");
}

#[test]
fn the_rank_sits_in_the_whole_part_of_u() {
    let (r, w) = setup();
    for level in 1..=3u8 {
        let m = mesh(&r, &w, level);
        let quads = m.vertices.chunks(4).filter(|q| q[0].texture == SHEET);
        for q in quads {
            let rank = q[0].uv[0].floor();
            assert!((1. ..=f32::from(level)).contains(&rank));
            assert!(q.iter().all(|v| v.uv[0].floor() == rank && v.uv[1] <= 1.));
            assert!(q.iter().all(|v| v.flags == FLAG_CARD));
        }
    }
}

#[test]
fn cover_leaves_room_for_blocks_and_grows_among_plants() {
    let (r, mut w) = setup();
    let count = |w: &World| cards(&mesh(&r, w, 3), SHEET).len();
    let open = count(&w);
    let (stone, reed) = (r.lookup("base:stone"), r.lookup("base:reed"));
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 4, z), reed.unwrap());
        }
    }
    assert_eq!(count(&w), open, "花草脚下照样长");
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 4, z), stone.unwrap());
        }
    }
    assert_eq!(count(&w), 0, "压着方块不长");
}

#[test]
fn a_tall_plant_stands_two_blocks_high_only_with_air_above() {
    let (r, mut w) = setup();
    let at = BlockPos::new(8, 14, 8);
    w.set_block(at, r.lookup("base:reed").unwrap());
    let m = mesh(&r, &w, 0);
    let top = |m: &MeshData, t: u32| {
        let of = m.vertices.iter().filter(|v| v.texture == t);
        of.map(|v| v.pos[1]).fold(0., f32::max)
    };
    assert_eq!(cards(&m, HIGH).len(), 2);
    let high = m.vertices.iter().filter(|v| v.texture == HIGH);
    assert!(
        high.map(|v| v.uv[0].floor()).all(|rank| rank == 4.),
        "总是画的记 4，和树叶的 0 分开"
    );
    assert!((15.4..=16.).contains(&top(&m, HIGH)));
    assert!(cards(&m, 3).is_empty());
    w.set_block(at.offset([0, 1, 0]), r.lookup("base:stone").unwrap());
    let m = mesh(&r, &w, 0);
    assert!(cards(&m, HIGH).is_empty());
    assert_eq!((cards(&m, 3).len(), top(&m, 3)), (2, 15.));
}

#[test]
fn tall_grass_takes_the_sheet_of_its_ground() {
    let (r, mut w) = setup();
    w.set_block(BlockPos::new(8, 4, 8), r.lookup("base:reed").unwrap());
    let m = mesh(&r, &w, 0);
    assert_eq!((cards(&m, SUITED).len(), cards(&m, HIGH).len()), (2, 0));
}
