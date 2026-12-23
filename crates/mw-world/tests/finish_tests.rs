//! 坡面连草与蓬松树叶的网格规则。

use mw_world::*;

const SIDE: u32 = 10;
const TOP: u32 = 11;
const CLUMP: u32 = 20;
const PETALS: u32 = 21;

struct Ids {
    grass: BlockId,
    stone: BlockId,
    leaves: BlockId,
    flower: BlockId,
}

fn setup(f: impl Fn(&mut World, &Ids)) -> (World, Registry) {
    let mut r = Registry::new();
    let mut grass = BlockDef::solid("base:grass", SIDE);
    grass.textures[2] = TOP;
    grass.finish.joins_slope = true;
    let mut leaves = BlockDef::solid("base:leaves", 3);
    leaves.opaque = false;
    leaves.finish.bushy = Some(CLUMP);
    let mut flower = BlockDef::solid("base:flower", 4);
    flower.opaque = false;
    flower.shape = Shape::Cross(Aabb::new([6, 0, 6], [26, 20, 26]));
    flower.finish.petals = Some(Petals {
        texture: PETALS,
        cell: 6,
        height: 10,
    });
    let ids = Ids {
        grass: r.register(grass).unwrap(),
        stone: r.register(BlockDef::solid("base:stone", 1)).unwrap(),
        leaves: r.register(leaves).unwrap(),
        flower: r.register(flower).unwrap(),
    };
    let mut w = World::new();
    for c in ChunkPos::new(0, 0, 0).neighbors26() {
        w.insert_chunk(c, Chunk::default());
    }
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    f(&mut w, &ids);
    (w, r)
}

fn at(w: &mut World, p: [Coord; 3], id: BlockId) {
    w.set_block(BlockPos::new(p[0], p[1], p[2]), id);
}

fn mesh(w: &World, r: &Registry, bushy_leaves: bool) -> MeshData {
    let detail = MeshDetail {
        bushy_leaves,
        cover: 0,
    };
    GreedyMesher
        .mesh_detail(w, r, ChunkPos::new(0, 0, 0), detail)
        .opaque
}

/// 朝 `face`、平面在 `x` 的面用的贴图。
fn textures(m: &MeshData, face: u8, x: f32) -> Vec<u32> {
    m.vertices
        .chunks(4)
        .filter(|q| q[0].face == face && q[0].pos[0] == x)
        .map(|q| q[0].texture)
        .collect()
}

#[test]
fn a_side_joins_only_when_the_next_step_down_joins_too() {
    for (low, want) in [(true, TOP), (false, SIDE)] {
        let (w, r) = setup(|w, i| {
            at(w, [4, 5, 4], i.grass);
            at(w, [5, 4, 4], if low { i.grass } else { i.stone });
        });
        let m = mesh(&w, &r, false);
        assert_eq!(textures(&m, 0, 5.), [want], "+X 朝着低一格的方块");
        assert_eq!(textures(&m, 1, 4.), [SIDE], "-X 外侧低一格是空气");
    }
}

#[test]
fn coarse_mesh_follows_the_same_slope_rule() {
    let (w, r) = setup(|w, i| {
        for d in 0..8 {
            let (x, y, z) = (d & 1, (d >> 1) & 1, d >> 2);
            at(w, [4 + x, 6 + y, 4 + z], i.grass);
            at(w, [6 + x, 4 + y, 4 + z], i.grass);
        }
    });
    let m = LodMesher::new(2)
        .mesh(&w, &r, ChunkPos::new(0, 0, 0))
        .opaque;
    assert_eq!(textures(&m, 0, 6.), [TOP]);
    assert_eq!(textures(&m, 1, 4.), [SIDE]);
}

fn cards(m: &MeshData) -> usize {
    let cards = m
        .vertices
        .iter()
        .filter(|v| v.flags & FLAG_CARD == FLAG_CARD);
    cards
        .inspect(|v| assert!(v.texture == CLUMP && v.uv[1] < 1., "叶簇不带花瓣的记号"))
        .count()
        / 4
}

#[test]
fn only_exposed_leaves_grow_clumps_and_hidden_leaf_faces_go() {
    let (w, r) = setup(|w, i| {
        for p in 0..27 {
            at(w, [4 + p % 3, 4 + p / 3 % 3, 4 + p / 9], i.leaves);
        }
    });
    let (plain, bushy) = (mesh(&w, &r, false), mesh(&w, &r, true));
    assert_eq!(cards(&plain), 0);
    // 26 个露出的方块各 2 到 4 张，中心那块没有。
    assert!((52..=104).contains(&cards(&bushy)), "{}", cards(&bushy));
    let shell = bushy
        .vertices
        .iter()
        .filter(|v| v.flags & FLAG_CARD != FLAG_CARD);
    let on_shell = |v: &Vertex| v.pos.iter().any(|&c| c == 4. || c == 7.);
    assert!(shell.clone().count() > 0 && shell.clone().all(on_shell));
    assert_eq!(bushy, mesh(&w, &r, true), "重建结果不变");
}

#[test]
fn clumps_face_outward_and_stay_within_one_block_of_their_leaf() {
    let (w, r) = setup(|w, i| {
        at(w, [8, 8, 8], i.leaves);
        for f in Face::ALL.into_iter().filter(|f| *f != Face::PosX) {
            let p = BlockPos::new(8, 8, 8).neighbor(f);
            at(w, [p.x, p.y, p.z], i.stone);
        }
    });
    let m = mesh(&w, &r, true);
    assert!((1..=2).contains(&cards(&m)), "只有朝外的一面");
    for q in m.vertices.chunks(4).filter(|q| q[0].flags == FLAG_CARD) {
        let e = |k: usize| [0, 1, 2].map(|a| q[k].pos[a] - q[0].pos[a]);
        let (a, b) = (e(1), e(2));
        assert!(a[1] * b[2] - a[2] * b[1] > 0., "逆时针的一面朝 +X");
        assert!(q.iter().flat_map(|v| v.pos).all(|c| c > 7. && c < 10.));
    }
}

#[test]
fn flowers_open_petals_near_the_player_only() {
    let (w, r) = setup(|w, ids| at(w, [5, 5, 5], ids.flower));
    let petals = |m: &MeshData| -> Vec<Vertex> {
        let of = |v: &&Vertex| v.texture == PETALS;
        m.vertices.iter().filter(of).copied().collect()
    };
    let near = mesh(&w, &r, true);
    assert!(petals(&mesh(&w, &r, false)).is_empty(), "远处只画十字面片");
    let found = petals(&near);
    assert_eq!(found.len(), 2 * 4 * 4, "两圈，每圈四片");
    for v in &found {
        // 第 6 格：横第 2、竖第 1。v 多出的 1 是花瓣的记号，叶簇没有，见上面 `cards`。
        assert!((0.5..=0.75).contains(&v.uv[0]) && (1.25..=1.5).contains(&v.uv[1]));
        assert!(v.pos.iter().all(|p| (5. ..=6.).contains(p)), "{:?}", v.pos);
        assert!(v.pos[1] >= 5. + 10. / 16.);
    }
    assert_eq!(near, mesh(&w, &r, true), "重建结果不变");
}
