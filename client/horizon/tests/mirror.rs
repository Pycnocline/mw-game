//! 加载范围外的山要映在水里，入水后不留下来。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_horizon::{Cell, Feed, Field, Horizon, ID};
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::submerged::Submerged;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

const SIZE: [u32; 2] = [240, 160];
const SURFACE: f32 = 5.5;
const FOG: [f32; 2] = [1500., 1600.];
/// 站在池边往下看水面，画面里没有天空和远山。
const DOWN: [Vec3; 2] = [Vec3::new(8., 8., 0.), Vec3::new(0., -0.75, 0.66)];
/// 在水里斜着往上看水面。
const UNDER: [Vec3; 2] = [Vec3::new(8., 4., 1.), Vec3::new(0., 0.42, 0.9)];

fn sheet(y: f32, flags: u8) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertices = corners.map(|(x, z)| ChunkVertex {
        pos: [x, y, z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags,
    });
    MeshPart {
        vertices: vertices.into(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn pool() -> ChunkMesh {
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: sheet(1., 0),
        translucent: sheet(SURFACE, flags::LIQUID | flags::FINE_UV),
        ..Default::default()
    }
}

/// 平地，南边 `away` 格外立着一道高 `top` 的墙。
fn wall(away: f32, top: f32) -> Field {
    Field::build(Field::origin_around([0, 0]), |_, z| Cell {
        top: if z as f32 > away { top } else { 0. },
        color: [220, 30, 20],
        water: None,
    })
}

fn shot(r: &mut Renderer, [eye, forward]: [Vec3; 2]) -> Vec<u8> {
    // 藏在水底地面下的方块，画面里看不到，只为让倒影多画一遍物体。
    let buried = [Cube {
        center: [8., -40., 8.],
        size: [1.; 3],
        color: 0,
        glow: 0.,
    }];
    let frame = Frame {
        eye: eye.into(),
        forward: forward.normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &buried,
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-mirror-{}.png", std::process::id()));
    // 头几帧的倒影还没稳。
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
fn far_hills_show_in_the_water_until_they_fade() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    let pack = ShaderPack::builtin_top();
    r.enable_voxels(&TileSet::placeholder(4), &pack)
        .expect("着色器包");
    r.time_of_day = 0.5;
    let (v, device) = r.voxels().expect("区块");
    assert_eq!(v.tier(), pack.tier, "着色器退回了别的档");
    v.fog = FOG;
    v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
        .into_iter()
        .fold(Effects::ALL, Effects::without);
    v.upload(device, &[pool()]);
    let feed = Feed::default();
    let own = feed.clone();
    r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
        .expect("装上");
    feed.borrow_mut().fog = FOG;
    feed.borrow_mut().near = 64.;
    let look = |r: &mut Renderer, view, away, top| {
        feed.borrow_mut().field = Some(wall(away, top));
        shot(r, view)
    };
    let dive = |r: &mut Renderer, on: bool| {
        let surface = SURFACE - 0.1;
        let over = Submerged {
            surface,
            sky: 1.,
            lamp: 0.,
        };
        r.voxels()
            .expect("区块")
            .0
            .set_submerged(on.then_some(over));
    };
    // 这时还没有映过远山。
    dive(&mut r, true);
    let clean = look(&mut r, UNDER, 300., 900.);
    dive(&mut r, false);
    let flat = look(&mut r, DOWN, 300., 0.);
    assert!(flat == look(&mut r, DOWN, 300., 0.), "静止时画面不变");
    assert!(flat != look(&mut r, DOWN, 300., 900.), "远山没有映在水里");
    assert!(
        flat == look(&mut r, DOWN, 1700., 1900.),
        "岸上已经看不见的山还映在水里"
    );

    look(&mut r, DOWN, 300., 900.);
    dive(&mut r, true);
    assert!(
        clean == look(&mut r, UNDER, 300., 900.),
        "入水后还留着水上的远山"
    );
}
