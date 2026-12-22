//! 光影的每项效果都能单独关掉，关掉后画面确实变；有直射光的地方有影子。没有离屏设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::{effects::Effects, surface::Surface, textures::TileSet};
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{rain::RainCover, ChunkMesh, MeshPart};

/// 朝上的一块板：高度、范围、标志、方块光。
fn slab(part: &mut MeshPart, y: f32, [x0, z0, x1, z1]: [f32; 4], flags: u8, block_light: u8) {
    let base = part.vertices.len() as u32;
    for (x, z) in [(x0, z0), (x0, z1), (x1, z1), (x1, z0)] {
        part.vertices.push(ChunkVertex {
            pos: [x, y, z],
            normal: 2,
            u: 0,
            v: 0,
            tile: 1,
            block_light,
            sky_light: 255,
            ao: 0,
            flags,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// 地面、悬空的板、一片叶子、一块发光方块和一片水。
fn scene() -> ChunkMesh {
    let (mut opaque, mut translucent) = (MeshPart::default(), MeshPart::default());
    slab(&mut opaque, 1., [0., 0., 16., 16.], 0, 0);
    slab(&mut opaque, 4., [6., 6., 9., 9.], 0, 0);
    slab(&mut opaque, 1.2, [1., 1., 3., 3.], flags::SWAY, 0);
    slab(&mut opaque, 1.2, [12., 1., 14., 3.], flags::EMISSIVE, 255);
    slab(&mut translucent, 1.5, [0., 10., 16., 16.], flags::LIQUID, 0);
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque,
        translucent,
        ..Default::default()
    }
}

fn open(pack: &ShaderPack) -> Option<Renderer> {
    open_as(pack, false)
}

/// `compat` 为真时不用多重采样，场景深度是另一种贴图。
fn open_as(pack: &ShaderPack, compat: bool) -> Option<Renderer> {
    let mut r = Renderer::offscreen([240, 160], compat).ok()?;
    r.set_glow(true).expect("后处理");
    r.enable_voxels(&tiles(), pack).expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    // 校验失败会悄悄换成基础档，这里要拦住。
    assert_eq!(v.tier(), pack.tier);
    v.upload(device, &[scene()]);
    Some(r)
}

/// 占位贴图，每种都透一半光，关掉透光才看得出差别。
fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(4);
    set.surfaces = vec![Surface::default(); 4];
    set.surfaces.iter_mut().for_each(|s| s.translucency = 128);
    set
}

fn shot(r: &mut Renderer, effects: Effects, time: f32, forward: Vec3) -> Vec<u8> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mw-low-{}-{id}.png", std::process::id()));
    r.time_of_day = time;
    r.voxels().expect("区块").0.effects = effects;
    let frame = Frame {
        eye: Vec3::new(8., 10., -5.),
        forward: forward.normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let data = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    data
}

#[test]
fn each_effect_can_be_switched_off_on_its_own() {
    for pack in [
        ShaderPack::builtin_low(),
        ShaderPack::builtin_high(),
        ShaderPack::builtin_top(),
    ] {
        let Some(mut r) = open(&pack) else { return };
        check_switches(&mut r, pack.tier);
    }
}

fn check_switches(r: &mut Renderer, tier: Tier) {
    let (down, up) = (Vec3::new(0., -0.7, 0.8), Vec3::new(0., 0.6, 0.8));
    for (name, effect, time, look) in [
        ("晚霞", Effects::SKY, 0.27, up),
        ("云", Effects::CLOUDS, 0.42, up),
        ("阴影", Effects::SHADOW, 0.42, down),
        ("灯火", Effects::LAMP, 0.0, down),
        ("水面", Effects::WATER, 0.42, down),
        ("树叶", Effects::LEAVES, 0.32, down),
        ("光柱", Effects::SHAFTS, 0.32, down),
        ("光晕", Effects::BLOOM, 0.0, down),
        ("曝光", Effects::EXPOSURE, 0.0, down),
    ] {
        // 时刻跳变后远处的阴影图晚一帧才重画，先空跑一帧。
        shot(r, Effects::ALL, time, look);
        let with = shot(r, Effects::ALL, time, look);
        let without = shot(r, Effects::ALL.without(effect), time, look);
        let changes = match effect {
            // 最高档的光柱连着雾一起算，见 `voxel/air.rs`。
            Effects::SHAFTS | Effects::BLOOM | Effects::EXPOSURE => {
                matches!(tier, Tier::High | Tier::Top)
            }
            _ => true,
        };
        assert_eq!(with != without, changes, "{tier:?} 关掉{name}");
        assert!(with == shot(r, Effects::ALL, time, look), "{name}重开");
    }
}

#[test]
fn high_only_effects_follow_every_sample_count_and_quality() {
    let down = Vec3::new(0., -0.7, 0.8);
    // 最高档自己固定单采样，窗口要不要多重采样都一样。
    let runs = [
        (ShaderPack::builtin_high(), false),
        (ShaderPack::builtin_high(), true),
        (ShaderPack::builtin_top(), false),
    ];
    for (pack, compat) in runs {
        let Some(mut r) = open_as(&pack, compat) else {
            return;
        };
        for (scale, temporal) in [(1., false), (0.67, false), (0.67, true), (1., true)] {
            r.set_quality(Quality {
                scale,
                temporal,
                sharpness: 0.3,
                ..Quality::default()
            });
            let mut cover = RainCover::default();
            cover.refresh([8., 10., -5.], 1, |[_, y, _]| Some(y >= 1), |_| 0.);
            r.voxels().expect("区块").0.set_rain(1., &cover);
            // 超分要多帧累积，每次从同样多的历史帧之后比较。
            let mut settled = |effects, time| {
                r.set_quality(Quality {
                    scale,
                    temporal: false,
                    sharpness: 0.3,
                    ..Quality::default()
                });
                shot(&mut r, effects, time, down);
                r.set_quality(Quality {
                    scale,
                    temporal,
                    sharpness: 0.3,
                    ..Quality::default()
                });
                shot(&mut r, effects, time, down)
            };
            for (effect, time) in [
                (Effects::SHAFTS, 0.32),
                (Effects::BLOOM, 0.32),
                // 白天的亮度可能正好不用调，夜里一定要调。
                (Effects::EXPOSURE, 0.),
                (Effects::RAIN, 0.32),
            ] {
                let with = settled(Effects::ALL, time);
                let without = settled(Effects::ALL.without(effect), time);
                assert!(
                    with != without,
                    "{:?} {effect:?} {compat} {scale} {temporal}",
                    pack.tier
                );
            }
        }
    }
}

#[test]
fn effects_do_not_reach_the_baseline() {
    let Some(mut r) = open(&ShaderPack::builtin()) else {
        return;
    };
    let look = Vec3::new(0., -0.4, 0.8);
    let all = shot(&mut r, Effects::ALL, 0.3, look);
    let none = shot(&mut r, Effects::ALL.without(Effects::ALL), 0.3, look);
    assert!(all == none);
}

/// 各档都画雨；关掉效果、雨停或整片有遮挡时，画面和没下雨一样。
#[test]
fn rain_falls_only_under_open_sky() {
    for pack in [
        ShaderPack::builtin(),
        ShaderPack::builtin_low(),
        ShaderPack::builtin_high(),
    ] {
        let Some(mut r) = open(&pack) else { return };
        let look = Vec3::new(0., -0.5, 0.8);
        let mut rain = |amount: f32, roof: bool, effects: Effects| {
            let mut cover = RainCover::default();
            cover.refresh([8., 10., -5.], 1, |[_, y, _]| Some(!roof && y >= 1), |_| 0.);
            r.voxels().expect("区块").0.set_rain(amount, &cover);
            shot(&mut r, effects, 0.42, look)
        };
        let dry = rain(0., false, Effects::ALL);
        let wet = rain(1., false, Effects::ALL);
        assert!(wet != dry, "{:?} 没画出雨", pack.tier);
        assert!(dry == rain(1., true, Effects::ALL), "屋顶下漏雨");
        assert!(dry == rain(1., false, Effects::ALL.without(Effects::RAIN)));
        assert!(dry == rain(0., false, Effects::ALL), "雨停后还有雨丝");
    }
}

/// 近处阴影图照不到的地方：高档仍有影子，低档算作全亮，不会整片误判成背光。
#[test]
fn far_ground_is_shaded_on_the_high_tier_and_never_falsely_dark() {
    let far = |x: i32| {
        let mut opaque = MeshPart::default();
        slab(&mut opaque, 1., [0., 0., 16., 16.], 0, 0);
        slab(&mut opaque, 7., [4., 4., 12., 12.], 0, 0);
        ChunkMesh {
            key: [x, 0, 0],
            revision: 1,
            opaque,
            ..Default::default()
        }
    };
    for pack in [ShaderPack::builtin_low(), ShaderPack::builtin_high()] {
        let Some(mut r) = open(&pack) else { return };
        // 太阳低的时候，一侧的地面沿光线方向超出近处阴影图的深度范围。
        for x in [-6, 6] {
            let (v, device) = r.voxels().expect("区块");
            v.clear();
            v.upload(device, &[far(x)]);
            let look = Vec3::new(x as f32, -0.4, 0.8);
            let with = shot(&mut r, Effects::ALL, 0.3, look);
            let without = shot(&mut r, Effects::ALL.without(Effects::SHADOW), 0.3, look);
            assert_eq!(
                with != without,
                pack.tier == Tier::High,
                "{:?} {x}",
                pack.tier
            );
        }
    }
}

/// 盖住整个画面时云图改画粗的，露出天空后换回来。
#[test]
fn cloud_sheet_coarsens_while_no_sky_is_on_screen() {
    let Some(mut r) = open(&ShaderPack::builtin_high()) else {
        return;
    };
    let mut floor = MeshPart::default();
    slab(&mut floor, 2., [-200., -200., 200., 200.], 0, 0);
    let (v, device) = r.voxels().expect("区块");
    v.upload(
        device,
        &[ChunkMesh {
            key: [0; 3],
            revision: 2,
            opaque: floor,
            ..Default::default()
        }],
    );
    let sheet = |r: &mut Renderer| r.voxels().expect("区块").0.cloud_sheet_size();
    let fine = Some([80, 54]);
    for _ in 0..3 {
        shot(&mut r, Effects::ALL, 0.5, Vec3::new(0.2, -1., 0.));
    }
    let mut hidden = sheet(&mut r);
    for _ in 0..12 {
        shot(&mut r, Effects::ALL, 0.5, Vec3::new(0.2, -1., 0.));
        hidden = sheet(&mut r);
    }
    assert_eq!(hidden, Some([20, 14]), "朝下看地面没有天空");
    for _ in 0..6 {
        shot(&mut r, Effects::ALL, 0.5, Vec3::new(0.2, 1., 0.));
    }
    assert_eq!(sheet(&mut r), fine);
}
