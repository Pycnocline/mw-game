//! 渲染原点：同一个场景摆在出生点和几千格、一千六百万格、±2^31±4096、±999 亿格外，
//! 画出来逐像素相同；相机来回走换了原点之后，已经送上去的区块也照原样画。没有能离屏渲染的设备时自动跳过。
use glam::{DVec3, Vec3};
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

const SIZE: [u32; 2] = [240, 160];
/// 地面铺多少个区块见方，视点在正中。
const ACROSS: i64 = 7;

fn quad(part: &mut MeshPart, corners: [[f32; 3]; 4], normal: u8, tile: u16, bits: u8) {
    let base = part.vertices.len() as u32;
    for pos in corners {
        part.vertices.push(ChunkVertex {
            pos,
            normal,
            u: 0,
            v: 0,
            tile,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: bits,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
}

/// 一块平地、一堵投影子的矮墙和一汪水。
fn plot(key: [i64; 3]) -> ChunkMesh {
    let (mut opaque, mut translucent) = (MeshPart::default(), MeshPart::default());
    let floor = [[0., 0., 0.], [0., 0., 16.], [16., 0., 16.], [16., 0., 0.]];
    quad(&mut opaque, floor, 2, 1, 0);
    let wall = [[4., 0., 8.], [4., 5., 8.], [9., 5., 8.], [9., 0., 8.]];
    quad(&mut opaque, wall, 5, 2, 0);
    let pond = [[10., 1., 2.], [10., 1., 7.], [15., 1., 7.], [15., 1., 2.]];
    quad(&mut translucent, pond, 2, 3, flags::LIQUID);
    ChunkMesh {
        key,
        revision: 1,
        opaque,
        translucent,
        ..Default::default()
    }
}

struct Stage {
    r: Renderer,
    path: std::path::PathBuf,
}

impl Stage {
    fn new(tier: Tier, name: &str) -> Option<Self> {
        let mut r = Renderer::offscreen(SIZE, false).ok()?;
        let pack = ShaderPack::load(None, tier);
        let used = r
            .enable_voxels(&TileSet::placeholder(4), &pack)
            .expect("着色器包");
        // 着色器包编不过会悄悄退回基础档，那样就没查到这一档。
        assert_eq!(used, pack.origin, "{tier:?}");
        // 云按绝对位置生成，各处本来就不同，由最后一个测试单独查。
        r.voxels().expect("区块").0.effects = Effects::ALL.without(Effects::CLOUDS);
        r.time_of_day = 0.67;
        let file = format!("mw-origin-{}-{tier:?}-{name}.png", std::process::id());
        Some(Self {
            r,
            path: std::env::temp_dir().join(file),
        })
    }

    /// 在区块 `corner` 起铺一片地。
    fn lay(&mut self, corner: [i64; 3]) {
        let base = DVec3::from_array(corner.map(|c| (c * 16) as f64));
        let middle = ACROSS as f64 * 8.;
        self.r.follow(base + DVec3::new(middle, 14.5, middle));
        let [cx, cy, cz] = corner;
        let keys = (0..ACROSS * ACROSS).map(|i| [cx + i % ACROSS, cy, cz + i / ACROSS]);
        let (v, device) = self.r.voxels().expect("区块");
        v.upload(device, &keys.map(plot).collect::<Vec<_>>());
    }

    /// 从这片地上空朝斜下方看一眼，返回像素。
    fn look(&mut self, corner: [i64; 3]) -> Vec<u8> {
        self.look_along(corner, Vec3::new(0.3, -0.55, 0.8))
    }

    fn look_along(&mut self, corner: [i64; 3], forward: Vec3) -> Vec<u8> {
        let base = DVec3::from_array(corner.map(|c| (c * 16) as f64));
        let middle = ACROSS as f64 * 8.;
        let at = |x: f64, y: f64, z: f64| (base + DVec3::new(x, y, z)).to_array();
        let cube = Cube {
            center: at(middle + 4., 2., middle + 12.),
            size: [2.; 3],
            color: 0xcc4422,
            glow: 0.,
        };
        let frame = Frame {
            up: Vec3::Y,
            eye: base + DVec3::new(middle, 14.5, middle),
            forward: forward.normalize(),
            seconds: 1.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: std::slice::from_ref(&cube),
            fov: 70.,
            far: 0.,
        };
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        self.r
            .draw(&frame, &ctx, output, Some(&self.path))
            .expect("绘制");
        let file = std::fs::File::open(&self.path).expect("截图");
        let mut reader = png::Decoder::new(file).read_info().expect("PNG");
        let mut data = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut data).expect("PNG");
        let _ = std::fs::remove_file(&self.path);
        data
    }
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

const TIERS: [Tier; 3] = [Tier::Baseline, Tier::High, Tier::Top];

#[test]
fn a_scene_looks_the_same_wherever_it_stands() {
    // 最高档的水波和水底光斑钉在世界里，挪了地方自然是另一片波，由下一条测试查。
    let still = |stage: &mut Stage, tier| {
        if tier == Tier::Top {
            let effects = &mut stage.r.voxels().expect("区块").0.effects;
            *effects = effects.without(Effects::WATER);
        }
    };
    let i32_lo = ((1i64 << 31) - 4096) / 16;
    let i32_hi = ((1i64 << 31) + 4096) / 16;
    // 999 亿格附近最近的 4096 整数倍（99_899_998_208 格）。
    let far_999 = (99_900_000_000i64 / 4096) * 256;
    let corners = [
        [512, 4, -768],
        [31_232, 4, 12_800],
        [-256_000, 4, -256_000],
        [i32_lo, 4, -i32_lo],
        [-i32_lo, 4, i32_lo],
        [i32_hi, 4, -i32_hi],
        [-i32_hi, 4, i32_hi],
        [far_999, 4, -far_999],
        [-far_999, 4, far_999],
    ];
    for tier in TIERS {
        let Some(mut near) = Stage::new(tier, "near") else {
            return;
        };
        still(&mut near, tier);
        near.lay([0, 4, 0]);
        let want = near.look([0, 4, 0]);
        // 区块坐标是 256 的整数倍（即 4096 格的整数倍）时，减原点后和出生点处完全一样。
        for corner in corners {
            let mut far = Stage::new(tier, "far").expect("已经有设备");
            still(&mut far, tier);
            far.lay(corner);
            let got = far.look(corner);
            assert_eq!(differing(&want, &got), 0, "{tier:?} {corner:?}");
        }
    }
}

#[test]
fn uploaded_chunks_survive_the_origin_moving() {
    for tier in TIERS {
        let Some(mut stage) = Stage::new(tier, "move") else {
            return;
        };
        let home = [256, 4, 256];
        stage.lay(home);
        // 离出生点不到 6144 格：原点还是零。
        let want = stage.look(home);
        // 走远换原点，再走回来：这时原点停在另一个值上。
        stage.look([1024, 4, 1024]);
        let got = stage.look(home);
        // 影子图的纹素按减过原点的坐标排，换原点后影子边缘会跳一点；水波和水底光斑不该跳；区块丢了、挪错了会有成片的像素对不上。
        let off = want.iter().zip(&got).filter(|(a, b)| a.abs_diff(**b) > 16);
        let share = off.count() as f32 / want.len() as f32;
        assert!(share < 0.003, "{tier:?}：{share} 的像素对不上");
    }
}

/// 站在同一处看天，云只由世界坐标决定，和原点停在哪无关。
#[test]
fn clouds_stay_put_when_the_origin_moves() {
    let Some(mut stage) = Stage::new(Tier::Top, "sky") else {
        return;
    };
    stage.r.voxels().expect("区块").0.effects = Effects::ALL;
    let up = Vec3::new(0.3, 0.6, 0.8);
    let home = [256, 4, 256];
    // 一个区块都没有时不画最高档的天空。
    stage.lay(home);
    // 上一帧看得见天，这一帧才画云，所以每处多画几帧。
    let mut settled = |at| {
        (0..4)
            .map(|_| stage.look_along(at, up))
            .last()
            .expect("画面")
    };
    let (want, elsewhere, got) = (settled(home), settled([1024, 4, 1024]), settled(home));
    let off = |other: &[u8]| {
        let far = want.iter().zip(other).filter(|(a, b)| a.abs_diff(**b) > 8);
        far.count() as f32 / want.len() as f32
    };
    // 先确认画面里真有云：换个地方看，天不一样。
    assert!(off(&elsewhere) > 0.1, "画面里没有云：{}", off(&elsewhere));
    assert!(off(&got) < 0.01, "{} 的像素对不上", off(&got));
}
