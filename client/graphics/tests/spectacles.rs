//! 冷却塔白汽和堆芯池水的蓝光在各档光影里都画得出来。没有离屏设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::energy::pool_glow;
use mw_scene::voxel::plume::Plume;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

/// 一块地面；没有区块时渲染器不画区块那几遍。
fn ground() -> ChunkMesh {
    let corner = |(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    };
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: MeshPart {
            vertices: [(0., 0.), (0., 16.), (16., 16.), (16., 0.)]
                .map(corner)
                .into(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

fn open(pack: &ShaderPack) -> Option<Renderer> {
    let mut r = Renderer::offscreen([240, 160], false).ok()?;
    r.set_glow(true).expect("后处理");
    r.enable_voxels(&TileSet::placeholder(4), pack)
        .expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[ground()]);
    r.time_of_day = 0.42;
    Some(r)
}

fn shot(r: &mut Renderer) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("mw-spectacle-{}.png", std::process::id()));
    let frame = Frame {
        eye: Vec3::new(8., 10., -5.).into(),
        forward: Vec3::new(0., -0.5, 0.8).normalize(),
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

/// 各档都画白汽和池水蓝光；浓淡为 0 或全拿掉时，画面和没有时一样。
#[test]
fn plumes_and_pool_glow_show_on_every_tier() {
    for pack in [
        ShaderPack::builtin(),
        ShaderPack::builtin_low(),
        ShaderPack::builtin_high(),
    ] {
        let Some(mut r) = open(&pack) else { return };
        let mut see = |plume: Option<f32>, glow: bool| {
            let plumes = plume.map(|strength| Plume {
                mouth: [8., 1., 8.],
                radius: 3.,
                strength,
            });
            let beams = pool_glow([8, 4, 4], 5., f32::from(u8::from(glow)));
            let (v, _) = r.voxels().expect("区块");
            // 先清空，免得白汽从上一张的浓淡慢慢过渡。
            v.set_plumes(&[], 0.);
            v.set_plumes(plumes.as_slice(), 0.);
            v.set_energy(beams.as_slice());
            shot(&mut r)
        };
        let none = see(None, false);
        assert!(see(Some(1.), false) != none, "{:?} 没画出白汽", pack.tier);
        assert!(see(None, true) != none, "{:?} 没画出蓝光", pack.tier);
        assert!(see(Some(0.), false) == none, "停着还在冒汽");
    }
}
