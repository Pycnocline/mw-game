//! 离世界原点很远时，只转视角，太阳照着的平地不能时亮时暗。没有能离屏渲染的设备时自动跳过。
//!
//! 最高档由深度反推像素的位置再查阴影图。深度若按世界坐标算，舍入误差随视角变，几十格外的
//! 地面会沉下去一截，被自己挡住，出现整块暗影和条纹。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const SIZE: [u32; 2] = [240, 160];
/// 地面铺多少个区块见方，视点在正中。
const ACROSS: i32 = 9;
const TURNS: u32 = 24;

/// 一个区块大小、朝上的平地，露天。
fn ground(key: [i32; 3]) -> ChunkMesh {
    let mut opaque = MeshPart::default();
    for (x, z) in [(0., 0.), (0., 16.), (16., 16.), (16., 0.)] {
        opaque.vertices.push(ChunkVertex {
            pos: [x, 0., z],
            normal: 2,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        });
    }
    opaque.indices.extend([0, 1, 2, 0, 2, 3]);
    ChunkMesh {
        key: key.map(i64::from),
        revision: 1,
        opaque,
        ..Default::default()
    }
}

/// 在区块 `corner` 起铺一片平地，从上空朝下转一圈，返回每个朝向里全部像素的亮度。
fn around(corner: [i32; 3]) -> Option<Vec<Vec<i32>>> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    // 云影随世界坐标变，会盖住要查的东西。
    v.effects = Effects::ALL.without(Effects::CLOUDS);
    let [cx, cy, cz] = corner;
    let keys = (0..ACROSS * ACROSS).map(|i| [cx + i % ACROSS, cy, cz + i / ACROSS]);
    v.upload(device, &keys.map(ground).collect::<Vec<_>>());
    let middle = ACROSS as f32 * 8.;
    let base = Vec3::from(corner.map(|c| c as f32 * 16.));
    // 下午四点，与玩家报告时相同。
    r.time_of_day = 0.67;
    let ctx = egui::Context::default();
    let name = format!("mw-far-{}-{cx}.png", std::process::id());
    let path = std::env::temp_dir().join(name);
    let turns = (0..TURNS).map(|k| {
        let yaw = k as f32 * std::f32::consts::TAU / TURNS as f32 + 0.1;
        let frame = Frame {
            up: Vec3::Y,
            eye: (base + Vec3::new(middle, 36.6, middle)).into(),
            forward: Vec3::new(yaw.sin(), -1.1, yaw.cos()).normalize(),
            seconds: 1.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 60.,
            far: 0.,
        };
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
        let file = std::fs::File::open(&path).expect("截图");
        let mut reader = png::Decoder::new(file).read_info().expect("PNG");
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut data).expect("PNG");
        data[..info.buffer_size()]
            .chunks_exact(info.color_type.samples())
            .map(|p| p[..3].iter().map(|&v| i32::from(v)).sum())
            .collect()
    });
    let turns = turns.collect();
    let _ = std::fs::remove_file(path);
    Some(turns)
}

#[test]
fn turning_the_view_never_darkens_sunlit_ground_far_from_the_origin() {
    let Some(near) = around([0, 4, 0]) else {
        return;
    };
    for corner in [[256, 4, 126], [1000, 4, -970]] {
        let far = around(corner).expect("已经有设备");
        for (k, (near, far)) in near.iter().zip(&far).enumerate() {
            let dark = near.iter().zip(far).filter(|(n, f)| *f * 5 < *n * 4);
            let share = dark.count() as f32 / near.len() as f32;
            assert!(
                share < 0.002,
                "{corner:?} 第 {k} 个朝向有 {share} 的地面变暗"
            );
        }
    }
}
