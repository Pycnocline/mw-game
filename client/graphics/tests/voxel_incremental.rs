//! 逐帧增量更新的渲染器与一次装好的渲染器，画面必须逐像素相同。
//!
//! 需要一块显卡或软件光栅化驱动；都没有时打印原因并跳过。
use glam::Vec3;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    textures::TileSet,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{vertex::ChunkVertex, ChunkMesh, MeshPart};
use std::collections::BTreeMap;
use std::path::Path;

const TILES: usize = 6;

/// 一块朝相机的方片，每个区块的位置、大小和贴图不同，画错槽位就看得出来。
fn quad(part: &mut MeshPart, key: [i32; 3], tile: u16) {
    let n = (key[0] * 5 + key[1] * 3 + key[2] * 7).rem_euclid(8) as f32;
    let (lo, hi, z) = (2. + n * 0.5, 9. + n * 0.7, 8.);
    let base = part.vertices.len() as u32;
    for (x, y) in [(lo, lo), (hi, lo), (lo, hi), (hi, hi)] {
        part.vertices.push(ChunkVertex {
            pos: [x, y, z],
            normal: 4,
            u: u8::from(x == hi),
            v: u8::from(y == hi),
            tile,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        });
    }
    let both_sides = [0, 1, 2, 2, 1, 3, 0, 2, 1, 2, 3, 1];
    part.indices.extend(both_sides.map(|i| base + i));
}

fn mesh(key: [i32; 3], revision: u64) -> ChunkMesh {
    let mut m = ChunkMesh {
        key: key.map(i64::from),
        revision,
        ..Default::default()
    };
    let pick = (key[0] + key[1] * 2 + key[2] * 3).rem_euclid(4) as u16;
    if pick < 3 {
        quad(&mut m.opaque, key, pick);
    }
    if pick % 2 == 1 {
        quad(&mut m.translucent, key, 3 + pick % 3);
    }
    m
}

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(TILES);
    for (i, layer) in set.layers.iter_mut().enumerate().skip(3) {
        for pixel in layer.chunks_mut(4) {
            pixel[i - 3] = 240;
            pixel[3] = 120;
        }
    }
    set
}

fn open(compat: bool, tier: Tier) -> Option<Renderer> {
    match Renderer::offscreen([240, 160], compat) {
        Ok(mut gpu) => {
            let pack = ShaderPack::builtin_for(tier);
            gpu.enable_voxels(&tiles(), &pack).unwrap();
            Some(gpu)
        }
        Err(e) => {
            eprintln!("没有可用的图形设备，跳过：{e}");
            None
        }
    }
}

fn shoot(gpu: &mut Renderer, eye: Vec3, file: &Path) -> Vec<u8> {
    let frame = Frame {
        eye: eye.into(),
        forward: Vec3::new(0.1, -0.1, -1.),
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
    gpu.draw(&frame, &ctx, ui, Some(file)).unwrap();
    std::fs::read(file).unwrap()
}

fn upload(gpu: &mut Renderer, meshes: &[ChunkMesh]) {
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.upload(device, meshes);
}

#[test]
fn incremental_updates_draw_the_same_picture_as_a_fresh_renderer() {
    let dir = std::env::temp_dir().join(format!("mw-incremental-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (compat, tier) in [
        (false, Tier::Baseline),
        (true, Tier::Baseline),
        (false, Tier::High),
    ] {
        let Some(mut live) = open(compat, tier) else {
            return;
        };
        let mut world = BTreeMap::new();
        let mut revision = 0;
        let mut last = Vec::new();
        // 原点缓冲从小长到大，跨过多次扩容；每一步都卸掉几块，再画一帧。
        for step in 0..8 {
            let mut fresh_meshes = Vec::new();
            for i in 0..90 * (step + 1) {
                let key = [i % 13 - 6, i / 13 % 5 - 2, -(i / 65) - step % 2];
                revision += 1;
                fresh_meshes.push(mesh(key, revision));
            }
            // 视野外的空区块只占槽位，用来把原点缓冲撑到扩容。
            for i in 0..1500 {
                let key = [i % 40, -60 - step, i / 40];
                revision += 1;
                fresh_meshes.push(ChunkMesh {
                    key: key.map(i64::from),
                    revision,
                    ..Default::default()
                });
            }
            upload(&mut live, &fresh_meshes);
            world.extend(fresh_meshes.into_iter().map(|m| (m.key, m)));
            let gone: Vec<_> = world.keys().copied().step_by(7).collect();
            for key in gone {
                live.voxels().unwrap().0.remove(key);
                world.remove(&key);
            }
            // 每次移动都超出远处阴影图的缓冲框，两边才以同一个位置为中心。
            let eye = Vec3::new((step / 2) as f32 * 9., 6., 30.);
            if tier == Tier::High {
                // 远处的影子在区块变更后最多晚二十帧更新，等它跟上再比。
                for _ in 0..21 {
                    shoot(&mut live, eye, &dir.join("live.png"));
                }
            }
            let got = shoot(&mut live, eye, &dir.join("live.png"));
            let mut whole = open(compat, tier).unwrap();
            let all: Vec<_> = world.values().cloned().collect();
            upload(&mut whole, &all);
            let want = shoot(&mut whole, eye, &dir.join("whole.png"));
            assert!(got == want, "第 {step} 步画面不同，{compat} {tier:?}");
            assert!(got != last, "每一步画面都应当有变化");
            last = got;
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
