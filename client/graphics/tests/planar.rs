//! 水中倒影：画面外的物体也要映在水里。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::sky::{DayCycle, SkyState};
use mw_scene::voxel::submerged::Submerged;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::sync::atomic::{AtomicU32, Ordering};

/// 在水里斜着往上看水面。
const UNDER: [Vec3; 2] = [Vec3::new(8., 5., 1.), Vec3::new(0., 0.42, 0.9)];

const OVER: Submerged = Submerged {
    surface: 5.9,
    sky: 1.,
    lamp: 0.,
};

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

/// 池底高 1、水面高 `top` 的一个区块。
fn pool(top: f32) -> ChunkMesh {
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: sheet(1., 0),
        translucent: sheet(top, flags::LIQUID | flags::FINE_UV),
        lamps: Vec::new(),
    }
}

fn shot(r: &mut Renderer, structures: &[Cube], moving: &[Cube], revision: u64) -> Vec<u8> {
    let view = [Vec3::new(8., 4., -4.), Vec3::new(0., -0.8, 0.6)];
    shot_from(r, view, structures, moving, revision)
}

fn shot_from(
    r: &mut Renderer,
    [eye, forward]: [Vec3; 2],
    structures: &[Cube],
    moving: &[Cube],
    revision: u64,
) -> Vec<u8> {
    // 几个测试同时跑，每张截图各用各的文件。
    static SHOTS: AtomicU32 = AtomicU32::new(0);
    let shot = SHOTS.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mw-planar-{}-{shot}.png", std::process::id()));
    let frame = Frame {
        eye: eye.into(),
        forward,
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
    v.upload(device, &[pool(1.5)]);
    let cube = |y: f32, z: f32, size: f32| Cube {
        center: [8., y.into(), z.into()],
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

#[test]
fn under_water_the_surface_shows_the_bottom_outside_the_picture() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[pool(6.)]);
    let dry = shot_from(&mut r, UNDER, &[], &[], 1);
    let (v, _) = r.voxels().expect("区块");
    v.set_submerged(Some(OVER));
    let empty = shot_from(&mut r, UNDER, &[], &[], 1);
    assert!(empty != dry, "水下没有水的颜色");
    let (v, _) = r.voxels().expect("区块");
    v.set_submerged(None);
    assert!(
        dry == shot_from(&mut r, UNDER, &[], &[], 1),
        "出水后画面没有还原"
    );
    let (v, _) = r.voxels().expect("区块");
    v.set_submerged(Some(OVER));
    let cube = |y: f32| Cube {
        center: [8., y.into(), 9.],
        size: [2.; 3],
        color: 0xff2000,
        glow: 1.,
    };
    // 在画面下方之外，全反射把它带进画面。
    assert!(
        empty != shot_from(&mut r, UNDER, &[], &[cube(2.)], 1),
        "水底的东西没有映在水面上"
    );
    // 露出画面之外、又在水面以上的，水下看不到它的倒影。
    let far_up = Cube {
        center: [8., 9., -9.],
        ..cube(0.)
    };
    assert!(
        empty == shot_from(&mut r, UNDER, &[], &[far_up], 1),
        "水面以上的东西被当成水底映下来了"
    );
}

#[test]
fn rain_rings_the_surface_only_while_it_rains() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[pool(1.5)]);
    // 只变阴，不画雨丝，画面的差别就只来自水面。
    let mut look = |overcast: f32, effects: Effects| {
        let (v, _) = r.voxels().expect("区块");
        v.sky_override = Some(SkyState {
            overcast,
            ..DayCycle::new(0.42).state()
        });
        v.effects = effects;
        shot(&mut r, &[], &[], 1)
    };
    let still = Effects::ALL.without(Effects::RAIN);
    assert!(look(1., Effects::ALL) != look(1., still), "水面没有涟漪");
    assert!(look(0., Effects::ALL) == look(0., still), "晴天也有涟漪");
}

/// 晨霾里有日光，可是照不进山洞：洞里的水面不该映出发亮的雾。
#[test]
fn no_sunlit_haze_shows_on_water_in_a_cave() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 7.5 / 24.;
    let mut look = |sky: u8| {
        let mut cave = pool(1.5);
        cave.revision = 2 + u64::from(sky);
        for part in [&mut cave.opaque, &mut cave.translucent] {
            part.vertices.iter_mut().for_each(|v| v.sky_light = sky);
        }
        let (v, device) = r.voxels().expect("区块");
        v.effects = Effects::ALL.without(Effects::EXPOSURE);
        v.upload(device, &[cave]);
        // 贴着水面看过去，反光最多。
        let view = [Vec3::new(8., 2.6, 1.), Vec3::new(0., -0.12, 1.)];
        let image = shot_from(&mut r, view, &[], &[], 1);
        // 画面中间偏下的一点水。
        let mut reader = png::Decoder::new(std::io::Cursor::new(image))
            .read_info()
            .expect("截图");
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).expect("像素");
        let at = (100 * 240 + 120) * 4;
        pixels[at..at + 3]
            .iter()
            .map(|&c| u32::from(c))
            .sum::<u32>()
    };
    let (open, cave) = (look(255), look(0));
    assert!(open > 100, "露天的水面是亮的：{open}");
    assert!(cave < 30, "洞里的水面太亮：{cave}，露天 {open}");
}

/// 四周都是岸的水塘比大海浑；从哪里走过来都一样。
#[test]
fn a_pond_is_murkier_than_the_sea() {
    let Ok(mut r) = Renderer::offscreen([240, 160], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let mut revision = 1;
    let mut look = |sea: bool| {
        revision += 1;
        let around = (-3..=3).flat_map(|x| (-3..=3).map(move |z| [x, 0, z]));
        let chunks: Vec<_> = around
            .map(|key| ChunkMesh {
                key,
                revision,
                translucent: if sea || key == [0; 3] {
                    pool(4.).translucent
                } else {
                    MeshPart::default()
                },
                ..pool(4.)
            })
            .collect();
        let (v, device) = r.voxels().expect("区块");
        v.upload(device, &chunks);
        shot(&mut r, &[], &[], 1)
    };
    let pond = look(false);
    let sea = look(true);
    assert!(pond != sea, "水塘和大海一样清");
    assert!(pond == look(false), "看过大海以后，水塘变了");
}
