//! 测试用的地面和格子，以及不经过摆放、由测试自己转好的参照。
use glam::{DMat3, DVec3, Vec3};
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    textures::TileSet,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{
    vertex::{flags, ChunkVertex},
    ChunkMesh, MeshPart, Placement, SpaceId,
};
use std::path::PathBuf;

pub const ID: SpaceId = SpaceId(7);
pub const TIERS: [Tier; 4] = [Tier::Baseline, Tier::Low, Tier::High, Tier::Top];
const NORMALS: [[f32; 3]; 6] = [
    [1., 0., 0.],
    [-1., 0., 0.],
    [0., 1., 0.],
    [0., -1., 0.],
    [0., 0., 1.],
    [0., 0., -1.],
];

/// 一个长方体的六个面，外侧逆时针。
pub fn slab(part: &mut MeshPart, lo: [f32; 3], hi: [f32; 3], tile: u16) {
    for (side, n) in NORMALS.iter().enumerate() {
        let n = Vec3::from(*n);
        let (axis, front) = (side / 2, side % 2 == 0);
        let u = [Vec3::Y, Vec3::Z, Vec3::X][axis];
        let v = n.cross(u);
        let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
        let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let base = part.vertices.len() as u32;
        for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            part.vertices.push(ChunkVertex {
                pos: (mid + half * (n + u * a + v * b)).to_array(),
                normal: side as u8,
                u: u8::from(a > 0.),
                v: u8::from(b > 0.),
                tile,
                block_light: 0,
                sky_light: 255,
                ao: u8::from(front),
                flags: 0,
            });
        }
        part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}

/// 静止的地面。
pub fn ground() -> Vec<ChunkMesh> {
    (-4..4)
        .flat_map(|x| (-4..4).map(move |z| [x, -1, z]))
        .map(|key| {
            let mut m = ChunkMesh {
                key,
                revision: 1,
                ..Default::default()
            };
            slab(&mut m.opaque, [0., 12., 0.], [16., 16., 16.], 0);
            m
        })
        .collect()
}

/// 格子里的几个区块，前后左右都不对称，转错方向就看得出来。
pub fn cargo() -> Vec<ChunkMesh> {
    [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, -1]]
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            let mut m = ChunkMesh {
                key,
                revision: 1,
                ..Default::default()
            };
            let i = i as f32;
            slab(&mut m.opaque, [1., 2., 3.], [9. + i, 7. + i, 6.], 1);
            slab(&mut m.opaque, [11., 1., 9.], [14., 13. - i, 15.], 2);
            if key == [0, 1, 0] {
                slab(&mut m.translucent, [2., 9., 9.], [9., 14., 10.], 3);
            }
            m
        })
        .collect()
}

/// 一池水：顶面带液体标志，侧面只有贴图和它相同。
pub fn pool() -> Vec<ChunkMesh> {
    let mut m = ChunkMesh {
        revision: 1,
        ..Default::default()
    };
    slab(&mut m.opaque, [1., 1., 2.], [15., 5., 13.], 1);
    slab(&mut m.translucent, [1., 5., 2.], [15., 9., 13.], 3);
    let tops = m.translucent.vertices.iter_mut().filter(|v| v.normal == 2);
    tops.for_each(|v| (v.flags, v.u, v.v) = (flags::LIQUID, 0, 0));
    vec![m]
}

/// 把格子里的网格按摆放转成静止区块。顶点相对新区块的原点，可以超出 0..16。
pub fn settled(meshes: &[ChunkMesh], place: Placement) -> Vec<ChunkMesh> {
    let turn = DMat3::from_quat(place.turn);
    let out = |p: [f32; 3], key: [i64; 3]| {
        let p = DVec3::from(Vec3::from(p)) + DVec3::from(key.map(|v| (v * 16) as f64));
        (place.at + turn * p).round()
    };
    let part = |part: &MeshPart, key: [i64; 3], to: [i64; 3]| MeshPart {
        vertices: part
            .vertices
            .iter()
            .map(|v| {
                let n = turn * DVec3::from(Vec3::from(NORMALS[usize::from(v.normal)]));
                let side = NORMALS
                    .iter()
                    .position(|m| n.distance(Vec3::from(*m).into()) < 1e-6)
                    .expect("只用四分之一圈的倍数");
                let world = out(v.pos, key) - DVec3::from(to.map(|v| (v * 16) as f64));
                ChunkVertex {
                    pos: world.as_vec3().to_array(),
                    normal: side as u8,
                    ..*v
                }
            })
            .collect(),
        indices: part.indices.clone(),
    };
    meshes
        .iter()
        .map(|m| {
            // 以转过来的区块中心所在的区块为新区块。
            let to = (out([8.; 3], m.key) / 16.).floor().as_i64vec3().to_array();
            ChunkMesh {
                key: to,
                revision: 1,
                opaque: part(&m.opaque, m.key, to),
                translucent: part(&m.translucent, m.key, to),
                ..Default::default()
            }
        })
        .collect()
}

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(4);
    for (i, layer) in set.layers.iter_mut().enumerate() {
        for (k, pixel) in layer.chunks_mut(4).enumerate() {
            let shade = 120 + (k % 7) as u8 * 12;
            pixel.copy_from_slice(&[shade, 90 + i as u8 * 40, 200 - i as u8 * 50, 255]);
            if i == 3 {
                pixel[3] = 110;
            }
        }
    }
    set
}

pub fn open(tier: Tier, compat: bool) -> Option<Renderer> {
    match Renderer::offscreen([320, 200], compat) {
        Ok(mut gpu) => {
            gpu.enable_voxels(&tiles(), &ShaderPack::builtin_for(tier))
                .unwrap();
            let (voxels, device) = gpu.voxels().unwrap();
            voxels.upload(device, &ground());
            Some(gpu)
        }
        Err(e) => {
            eprintln!("没有可用的图形设备，跳过：{e}");
            None
        }
    }
}

pub fn shoot(gpu: &mut Renderer) -> Vec<u8> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("mw-space-{}-{n}.png", std::process::id());
    let file: PathBuf = std::env::temp_dir().join(name);
    let eye = Vec3::new(30., 34., 46.);
    let frame = Frame {
        eye: eye.into(),
        forward: (Vec3::new(2., 8., 0.) - eye).normalize(),
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let ui = ctx.run_ui(Default::default(), |_| {});
    gpu.draw(&frame, &ctx, ui, Some(&file)).unwrap();
    let mut reader = png::Decoder::new(std::fs::File::open(&file).unwrap())
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut pixels).unwrap();
    std::fs::remove_file(&file).unwrap();
    pixels
}

pub fn place(gpu: &mut Renderer, to: Placement, cut: bool) {
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.place_space(device, ID, to, cut);
}

pub fn load(gpu: &mut Renderer) {
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.upload_space(device, ID, &cargo());
}
