//! 最高档的灯影：灯照不到的地方暗下来，灯光带着灯的颜色。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::lamps::Lamp;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 朝上的一块板，方块光不够强，但到处都有。
fn slab(part: &mut MeshPart, y: f32, [x0, z0, x1, z1]: [f32; 4]) {
    let base = part.vertices.len() as u32;
    for (x, z) in [(x0, z0), (x0, z1), (x1, z1), (x1, z0)] {
        part.vertices.push(ChunkVertex {
            pos: [x, y, z],
            normal: 2,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 150,
            sky_light: 0,
            ao: 0,
            flags: 0,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// 夜里的地面，中间上方一盏灯；`roof` 是灯和地面之间的板。返回每个像素的颜色。
fn shot(r: &mut Renderer, revision: u64, roof: bool, color: [u8; 3]) -> Vec<[u8; 3]> {
    let mut opaque = MeshPart::default();
    slab(&mut opaque, 1., [0., 0., 16., 16.]);
    if roof {
        slab(&mut opaque, 4., [6., 6., 9., 9.]);
    }
    let lamp = Lamp {
        at: [7.5, 6.5, 7.5],
        color,
        level: 14,
        side: [0; 3],
    };
    let mesh = ChunkMesh {
        key: [0; 3],
        revision,
        opaque,
        lamps: vec![lamp],
        ..Default::default()
    };
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[mesh]);
    let frame = Frame {
        up: Vec3::Y,
        eye: Vec3::new(8., 10., -5.).into(),
        forward: Vec3::new(0., -0.7, 0.8).normalize(),
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    r.time_of_day = 0.;
    let path = std::env::temp_dir().join(format!("mw-lamp-{}-{revision}.png", std::process::id()));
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

#[test]
fn lamps_cast_shadows_and_keep_their_colour() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    assert_eq!(r.voxels().expect("区块").0.tier(), Tier::Top);
    let white = [255; 3];
    let open = shot(&mut r, 1, false, white);
    let shaded = shot(&mut r, 2, true, white);
    let sum = |p: &[u8; 3]| p.iter().map(|&v| i32::from(v)).sum::<i32>();
    // 加了板就变暗的像素，是灯直接照到的地方。
    let direct: Vec<usize> = (0..open.len())
        .filter(|&i| sum(&open[i]) > sum(&shaded[i]) + 60)
        .collect();
    assert!(direct.len() > 200, "板下面没有影子");
    let green = shot(&mut r, 3, false, [40, 255, 60]);
    // 占位贴图自己有颜色，所以比的是同一批像素里绿和红的比例。
    let ratio = |image: &[[u8; 3]]| {
        let total = |c: usize| direct.iter().map(|&i| f32::from(image[i][c])).sum::<f32>();
        total(1) / total(0)
    };
    let (fire, colored) = (ratio(&open), ratio(&green));
    assert!(colored > 1.5 * fire, "灯光没有带上颜色：{fire} {colored}");
}
