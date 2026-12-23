//! 从高处往下看：脚下的真方块超出竖直加载范围时，远景要画出正下方那一格，
//! 不能拿加载圈边上的颜色顶替。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_horizon::{Cell, Feed, Field, Horizon, ID};
use mw_scene::scene::Frame;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};

const SIZE: [u32; 2] = [200, 200];
const GROUND: f32 = 64.;
/// 一座小山：离正下方多远、顶多高。
const HILL: (f32, f32) = (60., 120.);

fn land(top: f32, color: [u8; 3]) -> Cell {
    Cell {
        top,
        color,
        water: None,
    }
}

/// 正下方一百格以内是红的，再远是绿的；东边有一座蓝色小山。
fn field() -> Field {
    Field::build(Field::origin_around([0, 0]), |x, z| {
        let (x, z) = (x as f32, z as f32);
        if (x - HILL.0).hypot(z) < 14. {
            land(HILL.1, [0, 0, 200])
        } else if x.hypot(z) < 100. {
            land(GROUND, [200, 0, 0])
        } else {
            land(GROUND, [0, 200, 0])
        }
    })
}

/// 真方块铺的一小块地面的中间，躲开其他要看的地方。远景一格取最高处，常比真地面高一点。
const PATCH: Vec3 = Vec3::new(-24., GROUND - 1., 8.);

fn patch() -> ChunkMesh {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertices = corners.map(|(x, z)| ChunkVertex {
        pos: [x, 15., z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    });
    ChunkMesh {
        key: [-2, 3, 0],
        revision: 1,
        opaque: MeshPart {
            vertices: vertices.into(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

/// 从 `height` 高处看向 `target`，画面正中一小块的颜色。
fn middle(r: &mut Renderer, height: f32, target: Vec3) -> Vec<[u8; 3]> {
    let eye = Vec3::new(0.5, height, 0.5);
    let frame = Frame {
        eye: eye.into(),
        forward: (target - eye).normalize(),
        up: Vec3::Z,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-look-down-{}.png", std::process::id()));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut picture = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut picture).expect("截图");
    let _ = std::fs::remove_file(path);
    let [w, h] = SIZE.map(|v| v as usize);
    let window =
        (h / 2 - 5..h / 2 + 5).flat_map(|y| (w / 2 - 5..w / 2 + 5).map(move |x| y * w + x));
    window
        .map(|i| [picture[i * 4], picture[i * 4 + 1], picture[i * 4 + 2]])
        .collect()
}

/// 同上，只要正中那个像素。
fn center(r: &mut Renderer, height: f32, target: Vec3) -> [u8; 3] {
    middle(r, height, target)[55]
}

/// 红绿蓝里最亮的是哪一个。
fn hue(c: [u8; 3]) -> usize {
    (0..3).max_by_key(|&i| c[i]).unwrap_or(0)
}

#[test]
fn the_ground_below_is_the_ground_below() {
    for (tier, pack) in [ShaderPack::builtin_high(), ShaderPack::builtin_top()]
        .iter()
        .enumerate()
    {
        let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), pack)
            .expect("着色器包");
        r.time_of_day = 0.5;
        let (v, device) = r.voxels().expect("区块");
        assert_eq!(v.tier(), pack.tier, "着色器退回了别的档");
        v.fog = [3000., 4000.];
        v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
            .into_iter()
            .fold(Effects::ALL, Effects::without);
        // 没有真方块时最高档不走自己的画法。
        v.upload(device, &[patch()]);
        let bare = middle(&mut r, GROUND + 20., PATCH);
        let feed = Feed::default();
        let own = feed.clone();
        r.set_scene_effect(ID, |device| Box::new(Horizon::new(device, own)))
            .expect("装上");
        feed.borrow_mut().field = Some(field());
        feed.borrow_mut().fog = [3000., 4000.];
        feed.borrow_mut().near = 176.;
        for height in [150., 300., 600.] {
            // 加载范围往下六个区块，留一个区块重叠。
            for floor in [None, Some(height - 80.)] {
                // 最高档和真方块比深度，不补没载入的近处。
                if tier == 1 && floor.is_none() {
                    continue;
                }
                feed.borrow_mut().floor = floor;
                let mut look = |x: f32, y: f32| hue(center(&mut r, height, Vec3::new(x, y, 1.)));
                let case = format!("档位 {tier}，高 {height}，{floor:?}");
                assert_eq!(look(0.5, GROUND), 0, "正下方：{case}");
                assert_eq!(look(-90., GROUND), 0, "圈内：{case}");
                assert_eq!(look(-130., GROUND), 1, "圈外：{case}");
                // 比加载范围高的山头归真方块画，这里没有真方块，不查。
                if floor.is_none_or(|f| f > HILL.1) {
                    assert_eq!(look(HILL.0, HILL.1), 2, "小山：{case}");
                }
            }
        }
        // 站在地面上，脚下有真方块，远景不能盖在上面。
        feed.borrow_mut().floor = Some(GROUND - 80.);
        let near = middle(&mut r, GROUND + 20., PATCH);
        assert!(near == bare, "站在地面上：档位 {tier}");
    }
}
