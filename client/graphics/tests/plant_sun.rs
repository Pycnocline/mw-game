//! 最高档：花、高草和树叶的影子按贴图镂空，不是整块方形。没有能离屏渲染的设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 全透明的贴图和不透明的贴图。
const HOLE: u16 = 2;
const FULL: u16 = 3;

/// 朝上的一整片。
fn sheet(part: &mut MeshPart, y: f32, tile: u16, flags: u8) {
    let base = part.vertices.len() as u32;
    for (x, z) in [(0u8, 0u8), (0, 16), (16, 16), (16, 0)] {
        part.vertices.push(ChunkVertex {
            pos: [f32::from(x), y, f32::from(z)],
            normal: 2,
            u: x,
            v: z,
            tile,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// 正午，镜头在 `above` 那一片底下看地面，返回画面的平均亮度。
fn ground(r: &mut Renderer, revision: u64, above: Option<(u16, u8)>) -> f32 {
    let mut opaque = MeshPart::default();
    sheet(&mut opaque, 1., FULL, 0);
    if let Some((tile, flags)) = above {
        sheet(&mut opaque, 14., tile, flags);
    }
    let mesh = ChunkMesh {
        key: [0; 3],
        revision,
        opaque,
        ..Default::default()
    };
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[mesh]);
    let frame = Frame {
        eye: Vec3::new(8., 5., 7.).into(),
        forward: Vec3::new(0., -1., 0.2),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 40.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-plant-{}-{revision}.png", std::process::id()));
    for _ in 0..4 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).expect("截图");
    let _ = std::fs::remove_file(path);
    let lit = data
        .chunks_exact(4)
        .flat_map(|p| &p[..3])
        .map(|&v| f32::from(v));
    lit.sum::<f32>() / (data.len() / 4 * 3) as f32
}

#[test]
fn plants_shade_the_ground_only_where_their_texture_is_solid() {
    let Ok(mut r) = Renderer::offscreen([120, 80], false) else {
        return;
    };
    let mut set = TileSet::placeholder(4);
    let hole = &mut set.layers[usize::from(HOLE)];
    hole.chunks_exact_mut(4).for_each(|p| p[3] = 0);
    r.enable_voxels(&set, &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.5;
    let bare = ground(&mut r, 1, None);
    // 交叉的花草只带摆动，叶簇多一位。
    for (k, marks) in [flags::SWAY, flags::SWAY | 16].into_iter().enumerate() {
        let k = 2 + k as u64 * 2;
        let holed = ground(&mut r, k, Some((HOLE, marks)));
        let solid = ground(&mut r, k + 1, Some((FULL, marks)));
        assert!(solid < bare * 0.85, "{marks}：没有影子，{bare} 对 {solid}");
        assert!(
            (holed - bare).abs() < bare * 0.03,
            "{marks}：镂空处也有影子，{bare} 对 {holed}"
        );
    }
}
