//! 第九盏以后的灯没有阴影图，沿体素网格查遮挡。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::grid::{cell, Material, Tracing, CELLS};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::lamps::Lamp;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 夜里的地面，上方一盏灯；相机背后另有八盏，把阴影图占满。`side` 是那盏灯朝哪面发光。
fn scene(revision: u64, side: [i8; 3]) -> ChunkMesh {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertex = |(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 150,
        sky_light: 0,
        ao: 0,
        flags: 0,
    };
    let lamp = |at, level, side| Lamp {
        at,
        color: [255; 3],
        level,
        side,
    };
    let mut lamps: Vec<_> = (0..8)
        .map(|i| lamp([i as f32 + 4.5, 12.5, 0.5], 1, [0; 3]))
        .collect();
    lamps.push(lamp([7.5, 6.5, 9.5], 14, side));
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque: MeshPart {
            vertices: corners.map(vertex).to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        lamps,
        ..Default::default()
    }
}

/// 灯和地面之间在网格里放一块 3×3 的板，画面上看不见它。`glow` 是板自己发多亮。
fn plate(r: &mut Renderer, glow: u8) {
    let mut grid = r.grid_writer().expect("最高档要网格");
    let block = Material {
        tiles: [1; 6],
        emission: glow,
        ..Default::default()
    };
    grid.set_materials(vec![Material::default(), block]);
    let mut cells = [cell(0, 0, 10); CELLS];
    for (x, z) in (6..9).flat_map(|x| (8..11).map(move |z| (x, z))) {
        cells[x + z * 16 + 4 * 256] = cell(1, 0, 0);
    }
    grid.set([0; 3], &cells);
}

fn shot(r: &mut Renderer) -> Vec<i32> {
    let frame = Frame {
        up: Vec3::Y,
        eye: Vec3::new(8., 10., -2.).into(),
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
    let path = std::env::temp_dir().join(format!("mw-lamp-trace-{}.png", std::process::id()));
    // 第一帧画灯影图，第二帧各盏灯都归好位。
    for _ in 0..2 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let file = std::fs::File::open(&path).expect("截图");
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("PNG");
    let _ = std::fs::remove_file(path);
    data[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| p[..3].iter().map(|&v| i32::from(v)).sum())
        .collect()
}

#[test]
fn a_lamp_without_a_map_is_blocked_by_the_grid() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[scene(1, [0; 3])]);
    let darker = |a: &[i32], b: &[i32]| a.iter().zip(b).filter(|(a, b)| *a + 60 < **b).count();
    // 发光的板不挡灯光。
    plate(&mut r, 9);
    let open = shot(&mut r);
    plate(&mut r, 0);
    let shaded = shot(&mut r);
    assert!(darker(&shaded, &open) > 200, "板下面没有影子");
    // 不给灯查遮挡时，板不起作用。
    r.set_tracing(Tracing {
        lamps: 0,
        ..Tracing::default()
    });
    let plain = shot(&mut r);
    plate(&mut r, 9);
    assert!(plain == shot(&mut r));
    assert!(plain != open, "这盏灯没有逐盏算");
    // 朝上发光的灯照不到下面的地，哪怕中间没有东西挡。
    r.set_tracing(Tracing::default());
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[scene(2, [0, 1, 0])]);
    let upward = shot(&mut r);
    assert!(darker(&upward, &open) > 200, "灯从背面漏光");
}
