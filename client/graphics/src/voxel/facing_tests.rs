//! 分组不能丢面：凡是真正朝着观察者的三角形，都必须落在提交的四边形段里。
use super::facing::{arrange, FaceGroups, Facing};
use super::quads::Sides;
use glam::{Vec3, Vec3Swizzles};
use mw_scene::voxel::vertex::{flags, ChunkVertex, NORMALS};
use mw_scene::voxel::MeshPart;
use std::ops::Range;

/// 一格方块的六个面。
fn cube(part: &mut MeshPart, at: Vec3, flags: u8) {
    for (normal, n) in NORMALS.iter().enumerate() {
        let n = Vec3::from(n.map(|v| v as f32));
        let u = n.yzx().abs();
        let v = n.cross(u);
        quad(
            part,
            at + Vec3::splat(0.5) + n * 0.5,
            (u, v),
            (normal, flags),
        );
    }
}

fn quad(part: &mut MeshPart, mid: Vec3, (u, v): (Vec3, Vec3), look: (usize, u8)) {
    let base = part.vertices.len() as u32;
    for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        part.vertices.push(ChunkVertex {
            pos: (mid + u * a + v * b).to_array(),
            normal: look.0 as u8,
            u: 0,
            v: 0,
            tile: 0,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: look.1,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// 顶点着色器里的摆动。
fn swayed(v: &ChunkVertex, origin: Vec3, t: f32) -> Vec3 {
    let mut p = Vec3::from(v.pos) + origin;
    if v.flags & flags::SWAY != 0 {
        p.x += (t * 1.7 + p.z * 0.9 + p.y).sin() * 0.04;
        p.z += (t * 1.3 + p.x * 0.8).cos() * 0.04;
    }
    p - origin
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
    fn point(&mut self, low: f32, high: f32) -> Vec3 {
        Vec3::from([0; 3].map(|_| low + (high - low) * self.next()))
    }
}

fn scene(rng: &mut Rng) -> MeshPart {
    let mut part = MeshPart::default();
    for _ in 0..12 {
        let marks = if rng.next() < 0.4 { flags::SWAY } else { 0 };
        cube(&mut part, rng.point(0., 15.).floor(), marks);
    }
    let slanted = (Vec3::new(1., 0., 1.), Vec3::Y);
    quad(&mut part, Vec3::splat(4.), slanted, (0, 0));
    let flat = (Vec3::X, Vec3::NEG_Z);
    quad(&mut part, Vec3::splat(9.), flat, (2, flags::LIQUID));
    part
}

fn spans(faces: &FaceGroups, origin: Vec3, facing: Facing) -> Vec<Range<u32>> {
    let mut out = Vec::new();
    faces.spans(origin, facing, |span, sides| {
        assert_eq!(sides, Sides::Front);
        out.push(span)
    });
    out
}

#[test]
fn every_face_towards_the_viewer_is_submitted() {
    let mut rng = Rng(11);
    let (mut sent, mut total) = (0, 0);
    for round in 0..300 {
        let mut part = scene(&mut rng);
        // 一半的轮次把面重复多遍，背面多到不会被并进相邻的段。
        if round % 4 < 2 {
            part.indices = part.indices.repeat(12);
        }
        let origin = rng.point(-40., 40.).floor() * 16.;
        let (order, faces) = arrange(&part);
        let quads: Vec<_> = order.as_chunks::<4>().0.to_vec();
        let mut got: Vec<[u32; 3]> = quads
            .iter()
            .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect();
        let mut want = part.indices.as_chunks::<3>().0.to_vec();
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want, "三角形不多不少");

        let reach = if round % 2 == 0 { 20. } else { 160. };
        let eye = origin + Vec3::splat(8.) + rng.point(-reach, reach);
        let light = rng.point(-1., 1.).normalize();
        for facing in [Facing::Eye(eye), Facing::Light(light)] {
            let spans = spans(&faces, origin, facing);
            for (k, q) in (0u32..).zip(&quads) {
                let v = q.map(|i| &part.vertices[i as usize]);
                // 阴影图不摆动。
                let time = matches!(facing, Facing::Eye(_)).then(|| rng.next() * 60.);
                let p = v.map(|v| time.map_or(Vec3::from(v.pos), |t| swayed(v, origin, t)));
                let front = [[0, 1, 2], [0, 2, 3]].iter().any(|t| {
                    let [a, b, c] = t.map(|i: usize| p[i]);
                    let n = (b - a).cross(c - a);
                    match facing {
                        Facing::Eye(eye) => n.dot(eye - origin - a) > 0.,
                        Facing::Light(dir) => n.dot(dir) > 0.,
                    }
                });
                let drawn = spans.iter().any(|s| s.contains(&k));
                assert!(!front || drawn, "第 {round} 轮漏了朝着观察者的面");
                sent += u32::from(drawn);
                total += 1;
            }
        }
    }
    assert!(sent * 4 < total * 3, "应当省下可观的背面：{sent}/{total}");
}

#[test]
fn two_sided_plants_share_their_corners_and_are_always_drawn() {
    let mut part = MeshPart::default();
    let slanted = (Vec3::new(1., 0., 1.), Vec3::Y);
    for x in 0..3 {
        cube(&mut part, Vec3::splat(x as f32), 0);
        let base = part.vertices.len() as u32;
        quad(&mut part, Vec3::splat(4.), slanted, (2, 0));
        part.indices.extend([0, 2, 1, 0, 3, 2].map(|i| base + i));
    }
    let (order, faces) = arrange(&part);
    assert_eq!(order.len(), part.vertices.len(), "不多存顶点");
    let mut all = Vec::new();
    let under = Facing::Eye(Vec3::new(8., -50., 8.));
    faces.spans(Vec3::ZERO, under, |span, sides| all.push((span, sides)));
    assert_eq!(all.last(), Some(&(18..21, Sides::Both)));
    assert!(all[..all.len() - 1].iter().all(|(_, s)| *s == Sides::Front));
    let first: Vec<u32> = order[18 * 4..].iter().step_by(4).copied().collect();
    assert_eq!(first, [24, 52, 80], "组内保持原来的先后");
}

#[test]
fn folded_quads_are_always_drawn() {
    let mut part = MeshPart::default();
    quad(&mut part, Vec3::ZERO, (Vec3::X, Vec3::Y), (4, 0));
    // 第四个角折起来，后半个三角形换了朝向。
    part.vertices[3].pos[2] = 1.;
    let (_, faces) = arrange(&part);
    let behind = Facing::Eye(Vec3::new(0., 0., -50.));
    assert_eq!(
        spans(&faces, Vec3::ZERO, behind),
        [Range { start: 0, end: 1 }]
    );
}

#[test]
fn small_gaps_are_bridged() {
    let draw = |cubes: u32| {
        let mut part = MeshPart::default();
        for x in 0..cubes {
            let at = Vec3::new((x % 16) as f32, (x / 16) as f32, 0.);
            cube(&mut part, at, 0);
        }
        let (_, faces) = arrange(&part);
        spans(&faces, Vec3::ZERO, Facing::Eye(Vec3::splat(50.)))
    };
    // 从东、上、南看，三组之间各隔一组背面，每组每个方块一个四边形。
    assert_eq!(
        draw(32),
        [Range {
            start: 0,
            end: 32 * 5
        }]
    );
    assert_eq!(draw(33), [0..33, 66..99, 132..165]);
}

#[test]
fn faces_looking_the_same_way_go_front_to_back_by_block() {
    let mut part = MeshPart::default();
    // 网格会伸出区块一格。
    for x in [3., 9., 3., -1., 16.] {
        cube(&mut part, Vec3::splat(x), 0);
    }
    let (order, _) = arrange(&part);
    // 每个朝向五个四边形；朝正向的坐标大的在前，朝负向的反过来，同一格保持先后。
    for (side, group) in order.chunks_exact(5 * 4).enumerate() {
        let first: Vec<u32> = group.iter().step_by(4).map(|&i| i / 24).collect();
        let want = [[4, 1, 0, 2, 3], [3, 0, 2, 1, 4]][side % 2];
        assert_eq!(first, want, "朝向 {side}");
    }
}

#[test]
fn raised_details_stay_after_the_surface_they_sit_on() {
    // 先画底面，再画凸出 1/32 格的装饰。远处两者深度相等，后画的才留得住。
    for (n, v, side) in [(1., Vec3::NEG_Z, 2), (-1., Vec3::Z, 3)] {
        let mut part = MeshPart::default();
        let outer = if n > 0. { 6. } else { 5. };
        for y in [outer - n / 32., outer] {
            quad(&mut part, Vec3::new(2., y, 2.), (Vec3::X, v), (side, 0));
        }
        let (order, _) = arrange(&part);
        assert_eq!([order[0], order[4]], [0, 4], "朝向 {side}");
    }
}
