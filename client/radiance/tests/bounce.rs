//! 全局光照的行为：颜色会弹过来，墙不漏光，改了方块很快跟上，镜头不动时画面不跳。
//! 直接读受光贴图，不经过曝光和色调。没有能离屏渲染的设备时自动跳过。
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

struct Lab {
    gpu: Renderer,
    copy: Copied,
}

/// 高 1 的一块地面，画面里只有它。`a` 到 `b` 是两边的范围。
fn floor(a: f32, b: f32) -> ChunkMesh {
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
    fn new(floor: ChunkMesh) -> Option<Self> {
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
    fn build(&mut self, block: impl Fn(usize, usize, usize) -> (u16, u8)) {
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
            let (kind, sky) = block(i % 16, i / 256, i / 16 % 16);
            *c = cell(kind, sky, 0);
        }
        grid.set([0; 3], &cells);
    }

    /// 画一帧，返回受光贴图。
    fn frame(&mut self) -> Vec<[f32; 3]> {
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

    fn settle(&mut self, frames: usize) -> Vec<[f32; 3]> {
        (1..frames).for_each(|_| drop(self.frame()));
        let light = self.frame();
        assert!(!light.is_empty(), "一直没有算");
        light
    }
}

fn mean(light: &[[f32; 3]]) -> [f32; 3] {
    let n = light.len().max(1) as f32;
    [0, 1, 2].map(|c| light.iter().map(|v| v[c]).sum::<f32>() / n)
}

/// 露天的白地，远端立一堵墙。
fn wall(kind: u16) -> impl Fn(usize, usize, usize) -> (u16, u8) {
    move |_, y, z| match (y, z) {
        (0, _) => (1, 0),
        (1..=6, 12) => (kind, 0),
        _ => (0, 15),
    }
}

#[test]
fn a_red_wall_tints_the_floor_and_the_tint_follows_edits() {
    let Some(mut lab) = Lab::new(floor(0., 16.)) else {
        return;
    };
    // 天光本身偏蓝，所以看红减绿比没有墙时多出来多少。
    let tint = |light: &[[f32; 3]]| mean(light)[0] - mean(light)[1];
    lab.build(wall(0));
    let bare = tint(&lab.settle(60));
    lab.build(wall(2));
    let red = tint(&lab.settle(60)) - bare;
    eprintln!("红墙 {red:?}");
    assert!(red > 0.01, "没有带上墙的颜色");

    lab.build(wall(0));
    let goal = red * 0.1;
    let took = (1..200).find(|_| tint(&lab.frame()) - bare < goal);
    eprintln!("拆墙后 {took:?} 帧降到一成");
    assert!(took.is_some_and(|n| n <= 45));
}

#[test]
fn a_sealed_room_in_full_daylight_stays_dark() {
    let Some(mut lab) = Lab::new(floor(2., 14.)) else {
        return;
    };
    lab.build(|x, y, z| {
        let shell = y == 0 || y == 7 || [1, 14].contains(&x) || [1, 14].contains(&z);
        match (shell, (2..14).contains(&x) && (2..14).contains(&z) && y < 7) {
            (true, _) => (1, 0),
            (false, inside) => (0, if inside { 0 } else { 15 }),
        }
    });
    let light = lab.settle(40);
    let most = light.iter().flatten().fold(0f32, |a, &b| a.max(b));
    eprintln!("密室里最亮 {most}");
    assert!(most < 0.003, "漏光 {most}");
}

/// 棚子底下看得见的天少，要比露天暗得多。
#[test]
fn a_roof_darkens_what_it_covers() {
    let Some(mut lab) = Lab::new(floor(0., 16.)) else {
        return;
    };
    let roof = |on: bool| {
        move |x: usize, y, z: usize| match y {
            // 用黑的，免得棚边晒到的阳光弹进来。
            0 => (3, 0),
            4 if on => (3, 0),
            1..=3 if on => (0, 14 - x.min(15 - x).min(z).min(15 - z) as u8),
            _ => (0, 15),
        }
    };
    lab.build(roof(false));
    let open = mean(&lab.settle(40));
    lab.build(roof(true));
    let covered = mean(&lab.settle(80));
    eprintln!("露天 {open:?}，棚下 {covered:?}");
    let darker = |(c, o): (&f32, &f32)| *c < o * 0.5;
    assert!(covered.iter().zip(&open).all(darker), "棚下没有变暗");
}

#[test]
fn a_still_picture_does_not_flicker() {
    let Some(mut lab) = Lab::new(floor(0., 16.)) else {
        return;
    };
    lab.build(wall(1));
    let mut last = lab.settle(80);
    let (mut worst, mut sum) = (0f32, 0f32);
    let level = mean(&last)[1];
    for _ in 0..20 {
        let now = lab.frame();
        let step = |(a, b): (&[f32; 3], &[f32; 3])| (a[1] - b[1]).abs();
        let jump = last.iter().zip(&now).map(step).sum::<f32>() / now.len() as f32;
        (worst, sum) = (worst.max(jump / level), sum + jump / level);
        last = now;
    }
    eprintln!("平均亮度 {level}，逐帧跳动平均 {}，最大 {worst}", sum / 20.);
    assert!(worst < 0.01, "跳动 {worst}");
}
