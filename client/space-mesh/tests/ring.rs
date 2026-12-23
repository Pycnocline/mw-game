//! 大环网格的核对：接缝、朝向、光照和增量更新。
use glam::{DVec3, Vec3};
use mw_ring::{RingShape, Zone};
use mw_scene::voxel::vertex::RING_FIRST;
use mw_scene::voxel::{ChunkMesh, ChunkVertex};
use mw_space_mesh::{RingMesher, Update};
use mw_space_store::{Space, Spaces, Wrap};
use mw_world::{BlockDef, BlockId, BlockPos, Registry, AIR};
use std::collections::BTreeMap;

const SKIN: BlockId = BlockId(1);
const HULL: BlockId = BlockId(2);
const LAMP: BlockId = BlockId(3);

fn registry() -> Registry {
    let mut r = Registry::new();
    let lamp = BlockDef {
        emission: 14,
        ..BlockDef::solid("test:lamp", 3)
    };
    for (def, id) in [
        (BlockDef::solid("test:skin", 1), SKIN),
        (BlockDef::solid("test:hull", 2), HULL),
        (lamp, LAMP),
    ] {
        assert_eq!(r.register(def).unwrap(), id);
    }
    r
}

/// 铺好三层表皮的环，再放上 `extra`。
fn build(extra: &[(BlockPos, BlockId)]) -> Spaces {
    let mut spaces = Spaces::default();
    let key = spaces.create(Wrap::new(480, 80));
    let space = spaces.get_mut(key).unwrap();
    for u in 0..480 {
        for s in 0..80 {
            for h in -3..0 {
                space.set(BlockPos::new(u, h, s), SKIN);
            }
        }
    }
    for &(p, id) in extra {
        space.set(p, id);
    }
    space.take_changes();
    spaces
}

fn only(spaces: &mut Spaces) -> &mut Space {
    let key = spaces.iter().next().unwrap().0;
    spaces.get_mut(key).unwrap()
}

type Shown = BTreeMap<[i32; 3], ChunkMesh>;

fn show(shown: &mut Shown, update: Update) {
    for key in update.gone {
        shown.remove(&key);
    }
    for mesh in update.meshes {
        shown.insert(mesh.key.map(|v| i32::try_from(v).unwrap()), mesh);
    }
}

fn finish(m: &mut RingMesher, r: &Registry, shown: &mut Shown) {
    while m.waiting() > 0 {
        show(shown, m.step(0, 7, r, &|t| t as u16));
    }
}

fn whole(space: &Space, r: &Registry) -> (RingMesher, Shown) {
    let mut m = RingMesher::new(RingShape::legacy(), &space.cells(), HULL, r);
    let mut shown = Shown::new();
    finish(&mut m, r, &mut shown);
    (m, shown)
}

/// 每个面的四个角：空间里的位置和顶点。
fn faces(shown: &Shown) -> Vec<[(DVec3, ChunkVertex); 4]> {
    let mut out = Vec::new();
    for mesh in shown.values() {
        let o = DVec3::from_array(mesh.origin());
        for q in mesh.opaque.vertices.chunks_exact(4) {
            out.push([0, 1, 2, 3].map(|i| (o + Vec3::from(q[i].pos).as_dvec3(), q[i])));
        }
    }
    out
}

fn bits(p: DVec3) -> [i64; 3] {
    (p * 1000.).round().as_i64vec3().to_array()
}

#[test]
fn a_bare_ring_is_closed_and_evenly_lit() {
    let r = registry();
    let (_, shown) = whole(only(&mut build(&[])), &r);
    let faces = faces(&shown);
    // 只剩一层地面：没有接缝处的侧壁，也没有硬壳的底面。
    assert_eq!(faces.len(), 480 * 80);
    let mut edges: BTreeMap<_, i32> = BTreeMap::new();
    let shape = RingShape::legacy();
    for f in &faces {
        assert!(f.iter().all(|(_, v)| (v.sky_light, v.ao) == (255, 0)));
        assert!(f.iter().all(|(_, v)| v.normal == RING_FIRST + 2));
        for i in 0..4 {
            let (a, b) = (bits(f[i].0), bits(f[(i + 1) % 4].0));
            *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
        // 画出来的正面朝外。
        let n = (f[1].0 - f[0].0).cross(f[2].0 - f[0].0);
        let at = shape.to_flat(f[0].0.to_array());
        assert!(n.dot(DVec3::from_array(shape.frame(at.u, at.s).up)) > 0.);
    }
    // 每条边正好被两个方向相反的面共用，环面没有裂缝。
    assert_eq!(edges.len(), 2 * 480 * 80);
    assert!(edges.values().all(|n| *n == 0));
}

#[test]
fn faces_stay_close_to_the_chunk_they_are_filed_under() {
    let r = registry();
    let tower: Vec<_> = (0..20).map(|h| (BlockPos::new(100, h, 40), SKIN)).collect();
    let (_, shown) = whole(only(&mut build(&tower)), &r);
    for v in shown.values().flat_map(|m| &m.opaque.vertices) {
        assert!(v.pos.iter().all(|c| (-1.0..=17.0).contains(c)), "{v:?}");
    }
}

#[test]
fn light_crosses_the_seams() {
    let r = registry();
    // 同样的一盏灯，一盏离接缝远，一盏正好在两条接缝的角上，周围的亮度应当一样。
    let around = |at: BlockPos| {
        let (_, shown) = whole(only(&mut build(&[(at, LAMP)])), &r);
        let shape = RingShape::legacy();
        let mut lit: Vec<[i64; 4]> = Vec::new();
        for (p, v) in faces(&shown).into_iter().flatten() {
            let f = shape.to_flat(p.to_array());
            let c = mw_ring::Flat {
                u: f64::from(at.x),
                h: 0.,
                s: f64::from(at.z),
            };
            let d = shape.delta(c, f);
            if v.block_light > 0 {
                let [u, h, s] = [d.u, d.h, d.s].map(|c| (c * 100.).round() as i64);
                lit.push([u, h, s, i64::from(v.block_light)]);
            }
        }
        lit.sort_unstable();
        lit
    };
    let far = around(BlockPos::new(200, 0, 40));
    assert!(far.len() > 400);
    assert_eq!(far, around(BlockPos::new(0, 0, 0)));
    assert_eq!(far, around(BlockPos::new(479, 0, 79)));
}

#[test]
fn edits_end_up_the_same_as_building_from_scratch() {
    let r = registry();
    let mut spaces = build(&[]);
    let space = only(&mut spaces);
    let (mut m, mut shown) = whole(space, &r);
    let edits = [
        (BlockPos::new(0, -1, 0), AIR),
        (BlockPos::new(0, -2, 0), AIR),
        (BlockPos::new(0, -3, 0), AIR),
        (BlockPos::new(479, 0, 5), LAMP),
        (BlockPos::new(40, 15, 8), SKIN),
        (BlockPos::new(40, 16, 8), SKIN),
        (BlockPos::new(479, 0, 5), AIR),
    ];
    for (p, id) in edits {
        space.set(p, id);
        m.follow(&space.take_changes(), &r);
        assert!(m.waiting() > 0 && m.waiting() < 60, "{}", m.waiting());
        // 改动当场看得见，不用等远处的光照。
        let before = m.waiting();
        show(&mut shown, m.step(0, 0, &r, &|t| t as u16));
        assert!((1..=8).contains(&(before - m.waiting())));
        finish(&mut m, &r, &mut shown);
    }
    let fresh = whole(space, &r).1;
    assert_eq!(
        shown.keys().collect::<Vec<_>>(),
        fresh.keys().collect::<Vec<_>>()
    );
    for (key, mesh) in &fresh {
        assert_eq!(mesh.opaque, shown[key].opaque, "{key:?}");
    }
    m.resend();
    let again = m.step(0, 0, &r, &|t| t as u16);
    assert_eq!(again.meshes.len(), fresh.len());
    // 挖穿以后坑底是硬壳。
    let hull = faces(&shown)
        .iter()
        .flatten()
        .filter(|v| v.1.tile == 2)
        .count();
    assert_eq!(hull, 4);
}

#[test]
fn the_rim_is_bent_too() {
    let shape = RingShape::legacy();
    let r = registry();
    let (_, shown) = whole(only(&mut build(&[])), &r);
    let rim = faces(&shown)
        .iter()
        .filter(|f| shape.zone(shape.to_flat(f[0].0.to_array()).s) == Zone::Rim)
        .count();
    assert!(rim > 10_000, "{rim}");
}

#[test]
fn far_levels_are_much_cheaper_and_swap_in_one_go() {
    let shape = RingShape::legacy();
    let r = registry();
    let mut spaces = build(&[]);
    let space = only(&mut spaces);
    let (mut m, mut shown) = whole(space, &r);
    let fine = faces(&shown).len();
    for (level, share) in [(1, 8), (2, 20)] {
        let mut steps = 0;
        loop {
            let update = m.step(level, 7, &r, &|t| t as u16);
            steps += 1;
            let done = !update.meshes.is_empty();
            // 新的一档建完之前，画面上一直是原来那一档。
            assert!(done || update.gone.is_empty());
            show(&mut shown, update);
            if done {
                break;
            }
        }
        assert!(steps > 5 && m.waiting() == 0);
        let coarse = faces(&shown);
        assert!(coarse.len() * share < fine, "{} 对 {fine}", coarse.len());
        // 切开以后贴着环面走：角点离地面不超过一个粗格，整座还是闭合的一圈。
        let top = coarse.iter().filter(|f| f[0].1.normal == RING_FIRST + 2);
        let mut marks = std::collections::BTreeSet::new();
        for (at, _) in top.flatten() {
            let flat = shape.to_flat(at.to_array());
            assert!(flat.h.abs() < 0.1, "{}", flat.h);
            marks.insert((flat.u / 16.).round() as i32 % 30);
        }
        assert_eq!(marks.len(), 30);
        // 远处挖的一格，走近换回来时已经在了。
        space.set(BlockPos::new(100 * level as i32, -1, 40), AIR);
        m.follow(&space.take_changes(), &r);
    }
    finish_at_fine(&mut m, &r, &mut shown);
    assert_eq!(faces(&shown).len(), whole_faces(space, &r));
}

fn finish_at_fine(m: &mut RingMesher, r: &Registry, shown: &mut Shown) {
    for _ in 0..100 {
        show(shown, m.step(0, 7, r, &|t| t as u16));
    }
    assert_eq!(m.waiting(), 0);
}

fn whole_faces(space: &Space, r: &Registry) -> usize {
    faces(&whole(space, r).1).len()
}
