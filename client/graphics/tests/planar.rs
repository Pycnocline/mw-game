//! 水中倒影：画面外的物体也要映在水里。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 铺满一个区块的水平面。
fn sheet(y: f32, flags: u8) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    MeshPart {
        vertices: corners
            .map(|(x, z)| ChunkVertex {
                pos: [x, y, z],
                normal: 2,
                u: 0,
                v: 0,
                tile: 1,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn shot(r: &mut Renderer, structures: &[Cube], moving: &[Cube], revision: u64) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("mw-planar-{}.png", std::process::id()));
    let frame = Frame {
        eye: Vec3::new(8., 4., -4.),
        forward: Vec3::new(0., -0.8, 0.6),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures,
        revision,
        moving,
        fov: 80.,
        far: 0.,
    };
    // 头几帧的倒影和曝光还没稳。
    for _ in 0..4 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let data = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    data
}

#[test]
fn things_outside_the_picture_show_in_the_water() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().expect("区块");
    assert_eq!(v.tier(), Tier::Top);
    v.upload(
        device,
        &[ChunkMesh {
            key: [0; 3],
            revision: 1,
            opaque: sheet(1., 0),
            translucent: sheet(1.5, flags::LIQUID),
            lamps: Vec::new(),
        }],
    );
    let cube = |y: f32, z: f32, size: f32| Cube {
        center: [8., y, z],
        size: [size; 3],
        color: 0xff2000,
        glow: 1.,
    };
    // 在画面上方之外，倒影落在画面里。
    let above = [cube(9., 12., 3.)];
    // 埋在水底的地面下，正对着翻下去的相机，不该映上来。
    let below = [cube(0.4, 2., 0.8)];
    let empty = shot(&mut r, &[], &[], 1);
    assert!(empty == shot(&mut r, &[], &[], 1), "静止时画面不变");
    assert!(empty != shot(&mut r, &[], &above, 1), "其他玩家没有倒影");
    assert!(empty == shot(&mut r, &[], &below, 1), "水下的物体映上来了");
    assert!(empty != shot(&mut r, &above, &[], 2), "固定结构没有倒影");
}
