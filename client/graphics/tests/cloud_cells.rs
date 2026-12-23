//! 最高档的云图只画会被取用的格子。跳过多少都不能改变画面，所以和整张画的逐像素相同。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const EYE: Vec3 = Vec3::new(0.3, 70.2, 0.7);

/// 站在 `z` 处朝着视点、一格宽的一排窄墙，高矮不齐，天空从缺口里露出来。
fn fence(key: [i32; 3]) -> ChunkMesh {
    let mut opaque = MeshPart::default();
    for i in 0..16 {
        let x = i as f32;
        let top = 2. + ((i * 7 + key[0] * 5).rem_euclid(13)) as f32;
        let base = opaque.vertices.len() as u32;
        for (x, y) in [(x, 0.), (x, top), (x + 1., top), (x + 1., 0.)] {
            opaque.vertices.push(ChunkVertex {
                pos: [x, y, 8.],
                normal: 5,
                u: 0,
                v: 0,
                tile: 1,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: 0,
            });
        }
        opaque.indices.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
    }
    ChunkMesh {
        key: key.map(i64::from),
        revision: 1,
        opaque,
        ..Default::default()
    }
}

fn shots(size: [u32; 2], pack: &ShaderPack) -> Option<Vec<Vec<u8>>> {
    let mut r = Renderer::offscreen(size, false).ok()?;
    r.enable_voxels(&TileSet::placeholder(4), pack)
        .expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    // 近的一排不受雾影响，远的一排融进天空，两种都要取云图。
    v.fog = [90., 140.];
    let row = |z: i32| (-9..9).map(move |x| fence([x, 4, z]));
    v.upload(device, &row(2).chain(row(6)).collect::<Vec<_>>());
    r.time_of_day = 0.6;
    let ctx = egui::Context::default();
    let name = format!("mw-cells-{}-{}.png", std::process::id(), size[0]);
    let path = std::env::temp_dir().join(name);
    let turns = [-0.5f32, -0.2, 0.1, 0.45].map(|yaw| {
        let frame = Frame {
            up: Vec3::Y,
            eye: EYE.into(),
            forward: Vec3::new(yaw.sin(), 0.15, yaw.cos()).normalize(),
            seconds: 1.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 70.,
            far: 0.,
        };
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
        let file = std::fs::File::open(&path).expect("截图");
        let mut reader = png::Decoder::new(file).read_info().expect("PNG");
        let mut data = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut data).expect("PNG");
        data
    });
    let _ = std::fs::remove_file(path);
    Some(turns.into())
}

#[test]
fn skipped_cloud_cells_are_never_seen() {
    let skipping = ShaderPack::builtin_top();
    let call = "if !clouds_wanted(";
    let mut whole = skipping.clone();
    whole.source = whole.source.replace(call, "if false && !clouds_wanted(");
    assert_ne!(whole.source, skipping.source, "着色器里没有跳过这一步");
    // 单数的宽高也要对：云图的边长向上取整，一格不正好盖两个像素。
    for size in [[320, 200], [321, 201], [457, 257]] {
        let Some(want) = shots(size, &whole) else {
            return;
        };
        let got = shots(size, &skipping).expect("已经有设备");
        for (k, (want, got)) in want.iter().zip(&got).enumerate() {
            let off = want.iter().zip(got).filter(|(a, b)| a != b).count();
            assert_eq!(off, 0, "{size:?} 第 {k} 个朝向差了 {off} 个分量");
        }
    }
}
