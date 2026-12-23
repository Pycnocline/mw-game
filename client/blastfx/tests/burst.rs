//! 爆炸真的画得出来，散尽后画面和没炸过一样。没有能离屏渲染的设备时自动跳过。
use glam::{IVec3, Vec3};
use mw_blastfx::{Blast, BlastFx, Pile, Shared, Stage, ID};
use mw_graphics::grid::{cell, Material, CELLS};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const SIZE: [u32; 2] = [160, 104];

fn floor() -> ChunkMesh {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertex = |(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    };
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: MeshPart {
            vertices: corners.map(vertex).to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

fn solid(p: IVec3) -> bool {
    p.y < 1
}

struct Lab {
    gpu: Renderer,
    stage: Stage,
    shared: Shared,
}

impl Lab {
    fn new() -> Option<Self> {
        let mut gpu = Renderer::offscreen(SIZE, false).ok()?;
        gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
            .expect("着色器包");
        gpu.time_of_day = 0.42;
        let (v, device) = gpu.voxels().expect("区块");
        v.upload(device, &[floor()]);
        let shared = Shared::default();
        let theirs = shared.clone();
        gpu.set_scene_effect(ID, |device| Box::new(BlastFx::new(device, theirs)))
            .expect("爆炸通道");
        let mut grid = gpu.grid_writer().expect("网格");
        let stone = Material {
            albedo: [120; 3],
            tiles: [1; 6],
            ..Default::default()
        };
        grid.set_materials(vec![Material::default(), stone]);
        let mut cells = [0; CELLS];
        for (i, c) in cells.iter_mut().enumerate() {
            *c = cell(u16::from(i / 256 == 0), 15, 0);
        }
        grid.set([0; 3], &cells);
        Some(Self {
            gpu,
            stage: Stage::default(),
            shared,
        })
    }

    /// 往前走这么多帧，每帧都画，返回最后一帧的像素。
    fn play(&mut self, frames: u32, dt: f32) -> Vec<u8> {
        let path = std::env::temp_dir().join(format!("mw-blast-{}.png", std::process::id()));
        for _ in 0..frames {
            let forward = Vec3::new(0., -0.25, 0.97).normalize();
            let show = self.stage.frame(dt, &[], forward, &solid);
            self.shared.put(show);
            let frame = Frame {
                eye: Vec3::new(8., 5., -9.).into(),
                forward,
                up: Vec3::Y,
                seconds: 1.,
                landscape: &[],
                structures: &[],
                revision: 1,
                moving: &[],
                fov: 60.,
                far: 0.,
            };
            let ctx = egui::Context::default();
            let output = ctx.run_ui(Default::default(), |_| {});
            self.gpu
                .draw(&frame, &ctx, output, Some(&path))
                .expect("绘制");
        }
        let file = std::fs::File::open(&path).expect("截图");
        let mut reader = png::Decoder::new(file).read_info().expect("图片");
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).expect("像素");
        let _ = std::fs::remove_file(&path);
        pixels
    }
}

/// 有几成像素差得看得出来。
fn changed(a: &[u8], b: &[u8]) -> f32 {
    let far = |(a, b): (&[u8], &[u8])| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 24);
    let many = a.chunks(4).zip(b.chunks(4)).filter(|p| far(*p)).count();
    many as f32 / (a.len() / 4) as f32
}

#[test]
fn a_blast_fills_the_view_and_leaves_nothing_behind() {
    let Some(mut lab) = Lab::new() else {
        return;
    };
    let before = lab.play(6, 1. / 60.);
    let blast = Blast {
        at: Vec3::new(8.5, 1.5, 8.5),
        charges: 1.,
    };
    let pile = Pile {
        middle: blast.at,
        charges: 1.,
    };
    lab.stage.explode(&[blast], pile, &solid);
    let fire = changed(&before, &lab.play(12, 1. / 60.));
    let smoke = changed(&before, &lab.play(24, 1. / 20.));
    // 剩下的时间不用每帧都画。
    for _ in 0..1_000 {
        lab.stage.frame(1. / 60., &[], Vec3::Z, &solid);
    }
    let after = changed(&before, &lab.play(6, 1. / 60.));
    eprintln!("火 {fire:.3}，烟 {smoke:.3}，散尽后 {after:.4}");
    assert!(fire > 0.02 && smoke > 0.05, "没有画出来");
    assert!(after < 0.002, "散尽后还留着东西");
}
