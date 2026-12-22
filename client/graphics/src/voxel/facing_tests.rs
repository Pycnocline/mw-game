//! 分组不能丢面：凡是真正朝着观察者的三角形，都必须落在提交的索引段里。
use super::facing::{arrange, FaceGroups, Facing};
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
    faces.spans(origin, facing, |first, count| {
        out.push(first..first + count)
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
        let (indices, faces) = arrange(&part);
        let mut sorted = [part.indices.clone(), indices.clone()];
        sorted.iter_mut().for_each(|v| v.sort_unstable());
        assert_eq!(sorted[0], sorted[1], "三角形不多不少");

        let reach = if round % 2 == 0 { 20. } else { 160. };
        let eye = origin + Vec3::splat(8.) + rng.point(-reach, reach);
        let light = rng.point(-1., 1.).normalize();
        for facing in [Facing::Eye(eye), Facing::Light(light)] {
            let spans = spans(&faces, origin, facing);
            for (k, t) in (0u32..).step_by(3).zip(indices.chunks_exact(3)) {
                let v = [t[0], t[1], t[2]].map(|i| &part.vertices[i as usize]);
                // 阴影图不摆动。
                let time = matches!(facing, Facing::Eye(_)).then(|| rng.next() * 60.);
                let p = v.map(|v| time.map_or(Vec3::from(v.pos), |t| swayed(v, origin, t)));
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                let front = match facing {
                    Facing::Eye(eye) => n.dot(eye - origin - p[0]) > 0.,
                    Facing::Light(dir) => n.dot(dir) > 0.,
                };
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
fn small_gaps_are_bridged_and_order_inside_a_group_is_kept() {
    let draw = |cubes: u32| {
        let mut part = MeshPart::default();
        for x in 0..cubes {
            let at = Vec3::new((x % 16) as f32, (x / 16) as f32, 0.);
            cube(&mut part, at, 0);
        }
        let (indices, faces) = arrange(&part);
        let one_side = indices[..cubes as usize * 6].iter().step_by(6);
        assert!(one_side.is_sorted(), "组内保持原来的先后");
        spans(&faces, Vec3::ZERO, Facing::Eye(Vec3::splat(50.)))
    };
    // 从东、上、南看，三组之间各隔一组背面，每组每个方块 6 个索引。
    assert_eq!(
        draw(32),
        [Range {
            start: 0,
            end: 32 * 30
        }]
    );
    assert_eq!(draw(33), [0..198, 396..594, 792..990]);
}
