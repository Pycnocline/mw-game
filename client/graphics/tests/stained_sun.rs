//! 阳光穿过有色玻璃，照在地上带着玻璃的颜色；透过冰变暗；被实物挡住的、比地面低的玻璃不算数；玻璃拿走以后还原。没有能离屏渲染的设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::glow::Inside;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const GLASS: u16 = 2;

/// 朝上的一片，`x`、`z` 是范围。
fn sheet(y: f32, tile: u16, x: [f32; 2], z: [f32; 2]) -> MeshPart {
    let corners = [(x[0], z[0]), (x[0], z[1]), (x[1], z[1]), (x[1], z[0])];
    MeshPart {
        vertices: corners
            .map(|(x, z)| ChunkVertex {
                pos: [x, y, z],
                normal: 2,
                u: (x * 16.) as u8,
                v: (z * 16.) as u8,
                tile,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: 0,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn stack(parts: Vec<MeshPart>) -> MeshPart {
    parts.into_iter().fold(MeshPart::default(), |mut all, p| {
        let base = all.vertices.len() as u32;
        all.vertices.extend(p.vertices);
        all.indices.extend(p.indices.iter().map(|i| i + base));
        all
    })
}

/// `floors` 是不透明的几层，`glass` 是玻璃的几层，都写高度。
fn layers(revision: u64, floors: &[f32], glass: &[f32]) -> ChunkMesh {
    let all = |tile, heights: &[f32]| {
        let full = [0., 16.];
        stack(
            heights
                .iter()
                .map(|&y| sheet(y, tile, full, full))
                .collect(),
        )
    };
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque: all(3, floors),
        translucent: all(GLASS, glass),
        lamps: Vec::new(),
    }
}

fn world(revision: u64, glass: bool) -> ChunkMesh {
    layers(revision, &[1.], if glass { &[14.] } else { &[] })
}

fn renderer(inside: Inside) -> Option<Renderer> {
    let mut set = TileSet::placeholder(4);
    let glass = &mut set.layers[usize::from(GLASS)];
    glass.chunks_exact_mut(4).for_each(|p| p[3] = 0);
    set.surfaces = vec![Surface::default(); set.layers.len()];
    set.surfaces[usize::from(GLASS)].inside = Some(inside);
    let mut r = Renderer::offscreen([120, 80], false).ok()?;
    r.enable_voxels(&set, &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.5;
    Some(r)
}

/// 镜头在玻璃底下看地面，画面里没有玻璃。返回平均颜色。
fn shot(r: &mut Renderer, name: &str, scene: &ChunkMesh) -> [f32; 3] {
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, std::slice::from_ref(scene));
    let path = std::env::temp_dir().join(format!("mw-stained-{}-{name}.png", std::process::id()));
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
    for _ in 0..4 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    let mut data = vec![0; w * h * 4];
    reader.next_frame(&mut data).expect("截图");
    let _ = std::fs::remove_file(path);
    let mut sum = [0.; 3];
    for p in data.chunks_exact(4) {
        for (s, v) in sum.iter_mut().zip(p) {
            *s += f32::from(*v);
        }
    }
    sum.map(|s| s / (w * h) as f32)
}

#[test]
fn stained_glass_out_of_sight_colours_the_sunlit_ground_until_it_is_gone() {
    let red = |c: [f32; 3]| c[0] / c[2].max(1.);
    let stained = Inside {
        tint: [0xff, 0x30, 0x30],
        cloudy: 0,
    };
    let Some(mut r) = renderer(stained) else {
        return;
    };
    let bare = shot(&mut r, "bare", &world(1, false));
    let under = shot(&mut r, "under", &world(2, true));
    let after = shot(&mut r, "after", &world(3, false));
    assert!(red(under) > red(bare) * 1.3, "没有染色：{bare:?} {under:?}");
    assert_eq!(bare, after, "玻璃没了以后地面没有还原");

    let plain = Inside {
        tint: [0xfa, 0xfc, 0xfc],
        cloudy: 0,
    };
    let Some(mut r) = renderer(plain) else { return };
    let bare = shot(&mut r, "open", &world(1, false));
    let under = shot(&mut r, "plain", &world(2, true));
    let far = bare.iter().zip(under).map(|(a, b)| (a - b).abs());
    assert!(
        far.fold(0., f32::max) < 6.,
        "无色玻璃挡了光：{bare:?} {under:?}"
    );
}

/// 玻璃在下、地面在上：地面不沾它的颜色。中间隔着实物、上面另有一层玻璃时也一样。
#[test]
fn glass_below_a_floor_never_colours_it() {
    let stained = Inside {
        tint: [0xff, 0x30, 0x30],
        cloudy: 0,
    };
    let Some(mut r) = renderer(stained) else {
        return;
    };
    let roof = shot(&mut r, "roof", &layers(1, &[3.], &[14.]));
    let cellar = shot(&mut r, "cellar", &layers(2, &[3.], &[14., 1.]));
    let far = roof.iter().zip(cellar).map(|(a, b)| (a - b).abs());
    assert!(far.fold(0., f32::max) < 1.5, "{roof:?} {cellar:?}");
}

#[test]
fn ice_overhead_dims_the_ground() {
    let ice = Inside {
        tint: [0xcf, 0xea, 0xf6],
        cloudy: 50,
    };
    let Some(mut r) = renderer(ice) else { return };
    let bare = shot(&mut r, "no ice", &world(1, false));
    let under = shot(&mut r, "ice", &world(2, true));
    assert!(under[0] < bare[0] - 4., "{bare:?} {under:?}");
    assert!(
        under[2] / under[0] > bare[2] / bare[0],
        "{bare:?} {under:?}"
    );
}
