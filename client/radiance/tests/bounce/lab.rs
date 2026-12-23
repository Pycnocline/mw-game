//! 离屏的小场地：摆一个区块，画一帧，把受光贴图读回来。

use glam::Vec3;
use mw_graphics::effect::{GeometryInputs, SceneEffect};
use mw_graphics::grid::{cell, Material, CELLS};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_radiance::{Detail, Radiance, ID};
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::sync::{Arc, Mutex};
use wgpu::*;

const WHITE: u8 = 1;
const RED: u8 = 2;
const BLACK: u8 = 3;
const SIZE: [u32; 2] = [256, 160];

/// 抄出来的受光贴图和它的宽高。
type Copied = Arc<Mutex<Option<(Buffer, [u32; 2])>>>;

/// 照常工作，另外每帧把受光贴图抄出来。
struct Spy {
    inner: Radiance,
    copy: Copied,
}

impl SceneEffect for Spy {
    fn needs_grid(&self) -> bool {
        true
    }
    fn light(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        inputs: &GeometryInputs<'_>,
    ) {
        self.inner.light(device, queue, encoder, inputs);
        let texture = self.inner.indirect().expect("受光贴图").texture();
        let size = [texture.width(), texture.height()];
        let row = (size[0] * 8).next_multiple_of(256);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(row * size[1]),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        };
        let to = TexelCopyBufferInfo {
            buffer: &buffer,
            layout,
        };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), to, texture.size());
        *self.copy.lock().unwrap() = Some((buffer, size));
    }
    fn indirect(&self) -> Option<&TextureView> {
        self.inner.indirect()
    }
}

fn half(bits: u16) -> f32 {
    let (e, m) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023));
    let sign = if bits >> 15 == 1 { -1. } else { 1. };
    match e {
        0 => sign * m * 2f32.powi(-24),
        _ => sign * (1. + m / 1024.) * 2f32.powi(e - 15),
    }
}

pub struct Lab {
    gpu: Renderer,
    copy: Copied,
}

/// 高 1 的一块地面，画面里只有它。`a` 到 `b` 是两边的范围。
pub fn floor(a: f32, b: f32) -> ChunkMesh {
    let corners = [(a, a), (a, b), (b, b), (b, a)];
    let vertex = |(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        tile: WHITE.into(),
        sky_light: 255,
        u: 0,
        v: 0,
        block_light: 0,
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

impl Lab {
    pub fn new(floor: ChunkMesh) -> Option<Self> {
        let mut gpu = Renderer::offscreen(SIZE, false).ok()?;
        let mut tiles = TileSet::placeholder(4);
        let texels = (tiles.size * tiles.size) as usize;
        tiles.layers[usize::from(WHITE)] = [230, 230, 230, 255].repeat(texels);
        gpu.enable_voxels(&tiles, &ShaderPack::builtin_top())
            .expect("着色器包");
        gpu.keep_offscreen_target();
        gpu.time_of_day = 0.42;
        let (v, device) = gpu.voxels().expect("区块");
        v.upload(device, &[floor]);
        let copy = Arc::default();
        let theirs = Arc::clone(&copy);
        gpu.set_scene_effect(ID, |device| {
            let inner = Radiance::new(device, Detail::default());
            Box::new(Spy {
                inner,
                copy: theirs,
            })
        })
        .expect("全局光照");
        Some(Self { gpu, copy })
    }

    /// 按坐标摆一个区块：0 空气，1 白，2 红，3 黑，外加这一格空气里的天光。
    pub fn build(&mut self, block: impl Fn(usize, usize, usize) -> (u16, u8)) {
        self.build_lit(|x, y, z| {
            let (kind, sky) = block(x, y, z);
            (kind, sky, 0)
        });
    }

    /// 同上，最后再加一项方块光。
    pub fn build_lit(&mut self, block: impl Fn(usize, usize, usize) -> (u16, u8, u8)) {
        let of = |tile: u8, albedo| Material {
            albedo,
            tiles: [tile.into(); 6],
            ..Default::default()
        };
        let mut grid = self.gpu.grid_writer().expect("网格");
        grid.set_materials(vec![
            Material::default(),
            of(WHITE, [230; 3]),
            of(RED, [230, 20, 10]),
            of(BLACK, [20; 3]),
        ]);
        let mut cells = [0; CELLS];
        for (i, c) in cells.iter_mut().enumerate() {
            let (kind, sky, lamp) = block(i % 16, i / 256, i / 16 % 16);
            *c = cell(kind, sky, lamp);
        }
        grid.set([0; 3], &cells);
    }

    /// 画一帧，返回受光贴图。
    pub fn frame(&mut self) -> Vec<[f32; 3]> {
        let frame = Frame {
            eye: Vec3::new(8., 5., 3.).into(),
            forward: Vec3::new(0., -0.6, 0.8),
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
        self.gpu.draw(&frame, &ctx, output, None).expect("绘制");
        // 头一两帧管线和天空还没备好。
        let Some((buffer, size)) = self.copy.lock().unwrap().take() else {
            return Vec::new();
        };
        let (_, device) = self.gpu.voxels().expect("区块");
        buffer.map_async(MapMode::Read, .., |r| r.expect("读回"));
        device.poll(PollType::wait_indefinitely()).expect("等待");
        let data = buffer.get_mapped_range(..);
        let row = (size[0] * 8).next_multiple_of(256) as usize;
        let mut out = Vec::new();
        for y in 0..size[1] as usize {
            for x in 0..size[0] as usize {
                let at = y * row + x * 8;
                let v = |i: usize| half(u16::from_le_bytes([data[at + i], data[at + i + 1]]));
                if v(6) > 0. {
                    out.push([v(0), v(2), v(4)]);
                }
            }
        }
        out
    }

    pub fn settle(&mut self, frames: usize) -> Vec<[f32; 3]> {
        (1..frames).for_each(|_| drop(self.frame()));
        let light = self.frame();
        assert!(!light.is_empty(), "一直没有算");
        light
    }
}

pub fn mean(light: &[[f32; 3]]) -> [f32; 3] {
    let n = light.len().max(1) as f32;
    [0, 1, 2].map(|c| light.iter().map(|v| v[c]).sum::<f32>() / n)
}
