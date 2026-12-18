use mw_world::*;

#[allow(dead_code)]
struct Blocks {
    reg: Registry,
    stone: BlockId,
    machine: BlockId,
    log: BlockId,
    slab: BlockId,
    stairs: BlockId,
}

fn blocks() -> Blocks {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    // 顺序 +x -x +y -y +z -z；-z 面是前面。
    let machine = reg
        .register_stateful(
            BlockDef {
                textures: [1, 2, 3, 4, 5, 6],
                ..BlockDef::solid("base:machine", 1)
            },
            StateKind::Facing6,
        )
        .unwrap();
    let log = reg
        .register_stateful(
            BlockDef {
                textures: [11, 11, 12, 13, 11, 11],
                ..BlockDef::solid("base:log", 11)
            },
            StateKind::Axis,
        )
        .unwrap();
    let slab = reg
        .register_stateful(BlockDef::solid("base:slab", 7), StateKind::Slab)
        .unwrap();
    let stairs = reg
        .register_stateful(BlockDef::solid("base:stairs", 8), StateKind::Stairs)
        .unwrap();
    Blocks {
        reg,
        stone,
        machine,
        log,
        slab,
        stairs,
    }
}

fn world() -> World {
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

fn mesh(w: &World, r: &Registry, mesher: &dyn ChunkMesher) -> MeshData {
    mesher.mesh(w, r, ChunkPos::new(0, 0, 0)).opaque
}

#[test]
fn slab_mesh_is_a_half_height_box() {
    let b = blocks();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), b.slab);
    for m in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let out = mesh(&w, &b.reg, m);
        assert_eq!(out.vertices.len(), 24);
        let max_y = out.vertices.iter().map(|v| v.pos[1]).fold(0.0, f32::max);
        assert!((max_y - 3.5).abs() < 1e-6);
        // 侧面只有半格高，贴图坐标也只用下半。
        let side = out
            .vertices
            .iter()
            .find(|v| v.face == 0 && v.pos[1] > 3.2)
            .unwrap();
        assert!(
            (side.uv[0] - 0.5).abs() < 1e-6 || (side.uv[1] - 0.5).abs() < 1e-6 || side.uv[0] <= 0.5
        );
    }
}

#[test]
fn neighbours_cull_against_occluding_faces_only() {
    let b = blocks();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), b.slab);
    w.set_block(BlockPos::new(4, 3, 3), b.stone);
    w.set_block(BlockPos::new(3, 4, 3), b.stone);
    let out = mesh(&w, &b.reg, &FaceCullMesher);
    // 石头（4,3,3）的 -x 面贴着半砖侧面，半砖不整面遮挡，所以要画；
    // 石头（3,4,3）的底面被半砖顶面（半高）露出，也要画。
    let stone_a = out
        .vertices
        .iter()
        .filter(|v| v.face == 1 && v.pos[0] == 4.0 && v.texture == 1)
        .count();
    assert_eq!(stone_a, 4);
    // 半砖的底面贴着空气，顶面被上方石头的底面遮挡但半砖不接触它（半高），仍要画。
    let slab_top = out
        .vertices
        .iter()
        .filter(|v| v.face == 2 && v.texture == 7)
        .count();
    assert_eq!(slab_top, 4);
}

#[test]
fn full_block_hides_faces_against_a_slab_underside() {
    let b = blocks();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), b.stone);
    w.set_block(BlockPos::new(3, 4, 3), b.slab); // 下半砖放在石头上，底面贴石头顶面
    let out = mesh(&w, &b.reg, &FaceCullMesher);
    assert_eq!(
        out.vertices
            .iter()
            .filter(|v| v.face == 3 && v.texture == 7)
            .count(),
        0,
        "半砖底面被石头遮住"
    );
    assert_eq!(
        out.vertices
            .iter()
            .filter(|v| v.face == 2 && v.texture == 1)
            .count(),
        0,
        "石头顶面被半砖底面遮住"
    );
    let top = BlockId(b.slab.0 + 1);
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), top);
    w.set_block(BlockPos::new(3, 4, 3), b.stone);
    let out = mesh(&w, &b.reg, &FaceCullMesher);
    assert_eq!(
        out.vertices
            .iter()
            .filter(|v| v.face == 2 && v.texture == 7)
            .count(),
        0,
        "上半砖顶面被石头遮住"
    );
}

#[test]
fn stairs_mesh_hides_the_joint_and_faces_point_outward() {
    let b = blocks();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), b.stairs);
    let out = mesh(&w, &b.reg, &FaceCullMesher);
    // 下盒 6 面少 0，上盒底面被下盒顶面盖住：6 + 5 = 11 个四边形。
    assert_eq!(out.vertices.len() / 4, 11);
    for tri in out.indices.chunks(3) {
        let p: Vec<[f32; 3]> = tri.iter().map(|&i| out.vertices[i as usize].pos).collect();
        let f = Face::ALL[out.vertices[tri[0] as usize].face as usize].normal();
        let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let c = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let n = [
            a[1] * c[2] - a[2] * c[1],
            a[2] * c[0] - a[0] * c[2],
            a[0] * c[1] - a[1] * c[0],
        ];
        assert!(n[0] * f[0] as f32 + n[1] * f[1] as f32 + n[2] * f[2] as f32 > 0.0);
    }
}
