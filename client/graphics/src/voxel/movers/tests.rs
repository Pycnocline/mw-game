use super::super::layers::dedupe;
use super::super::textures::TileSet;
use super::*;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::MeshPart;

/// 朝 +Y 的小方片，左下角在 (`x`, `y`, `z`)。
fn tile_at(x: f32, y: f32, z: f32) -> Vec<ChunkVertex> {
    [(0., 0.), (0., 1.), (1., 1.), (1., 0.)]
        .map(|(dx, dz)| ChunkVertex {
            pos: [x + dx, y, z + dz],
            normal: 2,
            u: dx as u8,
            v: dz as u8,
            tile: 3,
            block_light: 40,
            sky_light: 200,
            ao: 1,
            flags: 8,
        })
        .to_vec()
}

fn mesh(key: [i64; 3], at: &[[f32; 3]]) -> ChunkMesh {
    let mut opaque = MeshPart::default();
    for &[x, y, z] in at {
        let b = opaque.vertices.len() as u32;
        opaque.vertices.extend(tile_at(x, y, z));
        opaque.indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    ChunkMesh {
        key,
        revision: 1,
        opaque,
        ..Default::default()
    }
}

fn quads(count: usize) -> Vec<Quad> {
    let at: Vec<_> = (0..count)
        .map(|i| [(i * 7 % 31) as f32, (i % 5) as f32, (i * 3 % 17) as f32])
        .collect();
    quad::of_mesh(&mesh([0; 3], &at), &LayerTable::default()).collect()
}

#[test]
fn a_quad_keeps_its_place_tile_and_light() {
    let mesh = mesh([1, 0, -1], &[[2., 3., 4.]]);
    // 前两个槽位的图相同，3 号槽位换成第 2 层。
    let set = TileSet {
        size: 1,
        layers: [0, 0, 5, 9].map(|c| vec![c; 4]).to_vec(),
        surfaces: vec![],
    };
    let table = dedupe(&set, 16).table;
    let found: Vec<_> = quad::of_mesh(&mesh, &table).collect();
    assert_eq!(found.len(), 1);
    let q = found[0];
    assert_eq!(q.at, Vec3::new(18., 3., -12.));
    assert_eq!(q.sides, [Vec3::Z, Vec3::X]);
    let [a, b, c] = q.packed().map(|r| r[3].to_le_bytes());
    assert_eq!(a, [2, 0, 8, 1], "贴图、标志、遮蔽");
    assert_eq!(b, [0, 0, 0, 1], "两个角的贴图坐标");
    assert_eq!(c, [1, 0, 40, 200], "第三个角、方块光、天光");
}

#[test]
fn flat_slivers_and_loose_triangles_are_left_out() {
    let mut thin = mesh([0; 3], &[[0.; 3]]);
    thin.opaque.vertices.iter_mut().for_each(|v| v.pos[0] = 0.);
    assert_eq!(quad::of_mesh(&thin, &LayerTable::default()).count(), 0);
    let mut loose = mesh([0; 3], &[[0.; 3]]);
    loose.opaque.indices = vec![0, 1, 2, 1, 2, 3];
    assert_eq!(quad::of_mesh(&loose, &LayerTable::default()).count(), 0);
}

/// 树里每个面恰好在一片叶子里，每个盒子都包得住它下面的面，跳转只往后。
#[test]
fn the_tree_holds_every_quad_once_and_never_jumps_back() {
    for count in [1, 4, 5, 9, 333, MOST] {
        let mut all = quads(count);
        let words = tree::pack(&mut all);
        assert!(words.len() <= tree::MOST_WORDS, "{count} 个面放不下");
        let [nodes, start, ..] = words[0];
        let mut seen = vec![0; count];
        for i in 0..nodes {
            let [lo, hi] = [0, 1].map(|k| words[(1 + 2 * i + k) as usize]);
            assert!(lo[3] > i && lo[3] <= nodes);
            let (first, held) = (hi[3] & 0xff_ffff, hi[3] >> 24);
            let corner = |w: [u32; 4]| Vec3::from([w[0], w[1], w[2]].map(f32::from_bits));
            for q in first..first + held {
                seen[q as usize] += 1;
                let [a, b] = all[q as usize].bounds();
                assert!(corner(lo).cmple(a).all() && corner(hi).cmpge(b).all());
                assert_eq!(corner(words[(start + 3 * q) as usize]), all[q as usize].at);
            }
        }
        assert!(seen.iter().all(|&n| n == 1));
    }
}

#[test]
fn a_crowd_keeps_the_nearest() {
    let mut all = quads(40);
    let eye = Vec3::new(3., 0., 3.);
    let mut far: Vec<_> = all.iter().map(|q| q.away(eye)).collect();
    far.sort_by(f32::total_cmp);
    nearest(&mut all, eye, 10);
    assert_eq!(all.len(), 10);
    assert!(all.iter().all(|q| q.away(eye) <= far[9]));
}
