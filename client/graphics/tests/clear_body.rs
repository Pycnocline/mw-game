//! 有厚度的透明方块（冰和玻璃）：看得到后面，冰越厚越蓝，有色玻璃把后面染色；没有它时水面一点不变。没有能离屏渲染的设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::glow::Inside;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

const ICE: u16 = 2;
const WATER: u16 = 1;

fn tiles(inside: Inside, alpha: u8) -> TileSet {
    let mut set = TileSet::placeholder(4);
    let ice = &mut set.layers[usize::from(ICE)];
    ice.chunks_exact_mut(4).for_each(|p| p[3] = alpha);
    // 第一行不透明：玻璃的边框，冰上只是一道霜。
    if inside.cloudy == 0 {
        ice[..16 * 4].fill(255);
    }
    set.surfaces = vec![Surface::default(); set.layers.len()];
    set.surfaces[usize::from(ICE)].inside = Some(inside);
    set
}

/// 铺满一个区块、朝上的水平面。
fn sheet(y: f32, tile: u16, flags: u8) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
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
                flags,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// 地面在高 1 的地方，上面依次叠着 `clear` 里的面。
fn ground(revision: u64, clear: &[MeshPart]) -> ChunkMesh {
    let mut translucent = MeshPart::default();
    for part in clear {
        let base = translucent.vertices.len() as u32;
        translucent.vertices.extend(&part.vertices);
        let shifted = part.indices.iter().map(|i| i + base);
        translucent.indices.extend(shifted);
    }
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque: sheet(1., 3, 0),
        translucent,
        lamps: Vec::new(),
    }
}

/// 俯视地面拍一张，返回画面中间一块的平均颜色和整张图。
fn shot(r: &mut Renderer, name: &str, scene: &ChunkMesh, moving: &[Cube]) -> ([f32; 3], Vec<u8>) {
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, std::slice::from_ref(scene));
    let path = std::env::temp_dir().join(format!("mw-clear-{}-{name}.png", std::process::id()));
    let frame = Frame {
        eye: Vec3::new(8., 9., 5.).into(),
        forward: Vec3::new(0., -1., 0.4),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving,
        fov: 50.,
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
    for y in h / 3..h * 2 / 3 {
        for x in w / 3..w * 2 / 3 {
            for (k, s) in sum.iter_mut().enumerate() {
                *s += f32::from(data[(y * w + x) * 4 + k]);
            }
        }
    }
    let count = ((h * 2 / 3 - h / 3) * (w * 2 / 3 - w / 3)) as f32;
    (sum.map(|s| s / count), data)
}

fn renderer() -> Option<Renderer> {
    renderer_with([0xcf, 0xea, 0xf6])
}

fn renderer_with(tint: [u8; 3]) -> Option<Renderer> {
    renderer_of(Inside { tint, cloudy: 50 }, 120)
}

fn renderer_of(inside: Inside, alpha: u8) -> Option<Renderer> {
    let mut r = Renderer::offscreen([240, 160], false).ok()?;
    r.enable_voxels(&tiles(inside, alpha), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, _) = r.voxels().expect("区块");
    assert_eq!(v.tier(), Tier::Top, "最高档没编译过");
    Some(r)
}

#[test]
fn thicker_ice_is_bluer_and_shows_what_is_behind_it() {
    let Some(mut r) = renderer() else { return };
    let blue = |c: [f32; 3]| c[2] / c[0].max(1.);
    let ice = |y| [sheet(y, ICE, 0)];
    let (bare, _) = shot(&mut r, "bare", &ground(1, &[]), &[]);
    let (thin, _) = shot(&mut r, "thin", &ground(2, &ice(1.5)), &[]);
    let thick_ice = ground(3, &ice(5.));
    let (thick, clear) = shot(&mut r, "thick", &thick_ice, &[]);
    assert!(
        blue(bare) < blue(thin) && blue(thin) < blue(thick),
        "越厚应当越蓝：{bare:?} {thin:?} {thick:?}"
    );
    let cube = Cube {
        center: [8., 1.6, 8.],
        size: [2.; 3],
        color: 0xff2000,
        glow: 1.,
    };
    let (_, frozen) = shot(&mut r, "frozen", &thick_ice, &[cube]);
    assert!(clear != frozen, "冻在冰里的东西看不见");
}

#[test]
fn ice_over_and_under_water_is_drawn_and_leaves_no_trace_when_gone() {
    let Some(mut r) = renderer() else { return };
    let water = || sheet(3., WATER, flags::LIQUID | flags::FINE_UV);
    let (_, open) = shot(&mut r, "open", &ground(1, &[water()]), &[]);
    let (_, over) = shot(
        &mut r,
        "over",
        &ground(2, &[water(), sheet(4., ICE, 0)]),
        &[],
    );
    let (_, under) = shot(
        &mut r,
        "under",
        &ground(3, &[water(), sheet(2., ICE, 0)]),
        &[],
    );
    assert!(open != over && open != under && over != under);
    // 先后写反也一样：冰和水的次序由深度定，不看网格里的先后。
    let swapped = ground(4, &[sheet(4., ICE, 0), water()]);
    assert!(over == shot(&mut r, "swapped", &swapped, &[]).1);
    assert!(
        open == shot(&mut r, "again", &ground(5, &[water()]), &[]).1,
        "冰没了以后水面没有还原"
    );
}

/// 红色的冰盖在水上，画面必须发红：漏画了冰，光靠雾和深度的变化骗不过去。
#[test]
fn ice_in_front_of_water_shows_its_own_colour_even_on_a_sealed_sea() {
    let Some(mut r) = renderer_with([0xff, 0x40, 0x40]) else {
        return;
    };
    let red = |c: [f32; 3]| c[0] / c[2].max(1.);
    let open = sheet(3., WATER, flags::LIQUID | flags::FINE_UV);
    let (bare, _) = shot(&mut r, "sea", &ground(1, std::slice::from_ref(&open)), &[]);
    let (over, _) = shot(&mut r, "red", &ground(2, &[open, sheet(5., ICE, 0)]), &[]);
    assert!(red(over) > red(bare) * 1.5, "{bare:?} {over:?}");

    // 整片封冻：水面贴着冰底，没有露天水面的标志，只能靠预先说明的贴图认出是水。
    let Some(mut r) = renderer_with([0xff, 0x40, 0x40]) else {
        return;
    };
    r.voxels().expect("区块").0.know_liquids(&[WATER]);
    let sealed = ground(1, &[sheet(3., WATER, 0), sheet(5., ICE, 0)]);
    let (sealed, _) = shot(&mut r, "sealed", &sealed, &[]);
    assert!(red(sealed) > red(bare) * 1.5, "{bare:?} {sealed:?}");
}

/// 无色玻璃几乎不改变后面的颜色，红玻璃把后面染红，都不会像冰那样发白。
#[test]
fn clear_glass_is_nearly_invisible_and_stained_glass_tints_what_is_behind() {
    let glass = |tint| renderer_of(Inside { tint, cloudy: 0 }, 0);
    let Some(mut r) = glass([255; 3]) else { return };
    let pane = |revision| ground(revision, &[sheet(4., ICE, 0)]);
    let (bare, open) = shot(&mut r, "no glass", &ground(1, &[]), &[]);
    let (clear, seen) = shot(&mut r, "clear glass", &pane(2), &[]);
    assert!(open != seen, "玻璃没有画出来");
    for (a, b) in bare.iter().zip(clear) {
        assert!((a - b).abs() < a * 0.15, "{bare:?} {clear:?}");
    }
    let Some(mut r) = glass([255, 60, 60]) else {
        return;
    };
    let (red, _) = shot(&mut r, "red glass", &pane(1), &[]);
    let share = |c: [f32; 3]| c[0] / c[2].max(1.);
    assert!(share(red) > share(bare) * 1.5, "{bare:?} {red:?}");
    assert!(red[0] < bare[0] * 1.15, "{bare:?} {red:?}");
}

/// 边框是实心的：后面再叠一层玻璃，前面这层的边框一点不变；旁边透亮的地方会变。
#[test]
fn a_glass_frame_hides_whatever_is_behind_it() {
    let red = Inside {
        tint: [255, 60, 60],
        cloudy: 0,
    };
    let Some(mut r) = renderer_of(red, 0) else {
        return;
    };
    let (_, one) = shot(&mut r, "one pane", &ground(1, &[sheet(4., ICE, 0)]), &[]);
    let both = [sheet(4., ICE, 0), sheet(2., ICE, 0)];
    let (_, two) = shot(&mut r, "two panes", &ground(2, &both), &[]);
    // 边框是白的，又没有染色，比透过红玻璃看到的一切都亮、都灰。
    let grey = |p: &[u8]| p[2] > 120 && p[0].abs_diff(p[2]) < 60;
    let (mut frame, mut kept) = (0, 0);
    for (a, b) in one.chunks_exact(4).zip(two.chunks_exact(4)) {
        if grey(a) {
            frame += 1;
            kept += usize::from((0..3).all(|k| a[k].abs_diff(b[k]) < 12));
        }
    }
    assert!(frame > 200, "没找到边框：{frame}");
    // 边框只有几个像素宽，两侧的像素经过抗锯齿会混进一点后面的颜色。
    assert!(kept * 4 > frame * 3, "边框被后面盖住了：{kept} / {frame}");
    assert!(one != two, "后面那层没有画出来");
}
