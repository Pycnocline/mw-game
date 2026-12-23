//! 画面检查：重复绘制的次数数得对，中间画面看得到，关掉后画面复原。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::peek::{Peek, HEAT};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const EDGE: u32 = 200;
const SOLID: u16 = 1;
/// 全部镂空的贴图。
const HOLE: u16 = 2;

/// 朝上的一块板，占满 z，x 从 `x` 起宽 3 格。
fn slab(part: &mut MeshPart, x: f32, y: f32, tile: u16) {
    let base = part.vertices.len() as u32;
    for (x, z) in [(x, 0.), (x, 16.), (x + 3., 16.), (x + 3., 0.)] {
        part.vertices.push(ChunkVertex {
            pos: [x, y, z],
            normal: 2,
            u: 0,
            v: 0,
            tile,
            block_light: 200,
            sky_light: 255,
            ao: 0,
            flags: 0,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// 五条并排的板，从上往下看，各条应数出的次数见 [`COUNTS`]。
fn strips() -> ChunkMesh {
    let (mut opaque, mut translucent) = (MeshPart::default(), MeshPart::default());
    // 只有一层。
    slab(&mut opaque, 0.5, 1., SOLID);
    // 先画远的再画近的，远的白画了。两层在同一格方块里，上传时不会重排先后。
    slab(&mut opaque, 3.5, 1.5, SOLID);
    slab(&mut opaque, 3.5, 2., SOLID);
    // 先画近的，远的被挡住，不着色。
    slab(&mut opaque, 6.5, 2., SOLID);
    slab(&mut opaque, 6.5, 1., SOLID);
    // 近的整块镂空：没画上去，但着色器跑过。
    slab(&mut opaque, 9.5, 2., HOLE);
    slab(&mut opaque, 9.5, 1., SOLID);
    // 实心上面盖两层半透明。
    slab(&mut opaque, 12.5, 1., SOLID);
    slab(&mut translucent, 12.5, 1.5, SOLID);
    slab(&mut translucent, 12.5, 2., SOLID);
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque,
        translucent,
        ..Default::default()
    }
}
const COUNTS: [usize; 5] = [1, 2, 1, 2, 3];

fn shot(r: &mut Renderer, name: &str) -> Vec<[u8; 3]> {
    let frame = Frame {
        up: Vec3::Z,
        eye: Vec3::new(8., 12., 8.).into(),
        forward: Vec3::NEG_Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-peek-{}-{name}.png", std::process::id()));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::fs::File::open(&path).expect("截图");
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("PNG");
    let _ = std::fs::remove_file(path);
    data[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

/// 第 `k` 条中间的像素。往下看、上方是 +Z 时，画面右边是 -X。
fn middle(image: &[[u8; 3]], k: usize) -> [u8; 3] {
    let off = (k as f32 * 3. + 2. - 8.) / 10.5 / 40f32.to_radians().tan();
    let x = ((1. - off) * 0.5 * EDGE as f32) as usize;
    image[EDGE as usize / 2 * EDGE as usize + x]
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= 3)
}

#[test]
fn overdraw_is_counted_exactly_and_turning_it_off_restores_the_picture() {
    let Ok(mut r) = Renderer::offscreen([EDGE; 2], false) else {
        return;
    };
    let tiles = TileSet {
        size: 4,
        layers: vec![vec![255; 64], vec![180; 64], vec![0; 64]],
        surfaces: vec![],
    };
    for tier in [Tier::Baseline, Tier::Low, Tier::High, Tier::Top] {
        r.enable_voxels(&tiles, &ShaderPack::builtin_for(tier))
            .expect("着色器包");
        let (v, device) = r.voxels().expect("区块");
        assert_eq!(v.tier(), tier);
        v.upload(device, &[strips()]);
        // 头几帧阴影和曝光还没稳定。
        for _ in 0..3 {
            shot(&mut r, "warm");
        }
        let plain = shot(&mut r, "plain");
        r.set_peek(Some(Peek::Overdraw));
        let heat = shot(&mut r, "heat");
        for (k, n) in COUNTS.into_iter().enumerate() {
            let got = middle(&heat, k);
            assert!(near(got, HEAT[n]), "{tier:?} 第 {k} 条应是 {n} 遍：{got:?}");
        }
        assert!(near(heat[0], HEAT[0]), "{tier:?} 空处没有画东西");

        let all = r.peeks();
        assert!(all.contains(&Peek::Depth) && all[0] == Peek::Overdraw);
        assert_eq!(all.contains(&Peek::Normal), tier == Tier::Top);
        for what in all {
            r.set_peek(Some(what));
            assert!(shot(&mut r, "peek") != plain, "{tier:?} {what:?} 没有显示");
        }
        r.set_peek(Some(Peek::Depth));
        let depth = shot(&mut r, "depth");
        let [low, high] = [0, 1].map(|k| middle(&depth, k)[0]);
        assert!(high > low && low > 100, "{tier:?} 近处更亮：{high} {low}");
        assert_eq!(depth[0], [0; 3], "{tier:?} 天空没有深度");

        // 这一档没有的画面照平常显示。
        r.set_peek(Some(Peek::Upscaled));
        assert!(shot(&mut r, "absent") == plain, "{tier:?}");
        r.set_peek(None);
        assert!(shot(&mut r, "off") == plain, "{tier:?}");
    }
}
