//! 光滑的墙要映出会动的模型：别人、生物，和第一人称时看不见的自己，而且跟着这一帧的姿势走。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::grid::Tracing;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::glow::Glow;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart, Placement, SpaceId};
use std::sync::atomic::{AtomicU32, Ordering};

const MIRROR: u16 = 1;
const RED: u16 = 2;
const SIZE: [u32; 2] = [240, 160];
/// 离出生点很远的地方，渲染原点不在零。
const AFAR: i64 = 8192;

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(3);
    let texels = (set.size * set.size) as usize;
    set.layers[usize::from(RED)] = [255, 10, 0, 255].repeat(texels);
    let map = [245, 255, 0, 128].repeat(texels);
    let metal = Surface::new(Some(map), 1, 1, Glow::default());
    set.surfaces = vec![Surface::default(), metal];
    set
}

fn quad(out: &mut MeshPart, corners: [Vec3; 4], normal: u8, tile: u16) {
    let base = out.vertices.len() as u32;
    out.vertices.extend(corners.map(|p| ChunkVertex {
        pos: p.to_array(),
        normal,
        tile,
        sky_light: 255,
        u: 0,
        v: 0,
        block_light: 0,
        ao: 0,
        flags: 0,
    }));
    out.indices
        .extend([0, 1, 2, 0, 2, 3].map(|i: u32| base + i));
}

fn mesh(x: i64, opaque: MeshPart) -> ChunkMesh {
    ChunkMesh {
        key: [x / 16, 0, 0],
        revision: 1,
        opaque,
        ..Default::default()
    }
}

/// 朝 -Z 的镜子，立在 z = 12。
fn mirror(x: i64) -> ChunkMesh {
    let mut part = MeshPart::default();
    let p = |x, y| Vec3::new(x, y, 12.);
    let corners = [p(16., 0.), p(0., 0.), p(0., 16.), p(16., 16.)];
    quad(&mut part, corners, 5, MIRROR);
    mesh(x, part)
}

/// 相机背后一块朝 +Z 的红板，中心在 `at`。
fn body(x: i64, at: Vec3) -> Vec<ChunkMesh> {
    let mut part = MeshPart::default();
    let p = |dx: f32, dy: f32| at + Vec3::new(dx, dy, 0.);
    let corners = [p(-1., -1.), p(1., -1.), p(1., 1.), p(-1., 1.)];
    quad(&mut part, corners, 4, RED);
    vec![mesh(x, part)]
}

fn renderer(x: i64) -> Option<Renderer> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    r.enable_voxels(&tiles(), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[mirror(x)]);
    Some(r)
}

/// 画面里明显发红的像素：有多少个，平均在第几列。
fn red(r: &mut Renderer, x: i64) -> (usize, f64) {
    static SHOTS: AtomicU32 = AtomicU32::new(0);
    let shot = SHOTS.fetch_add(1, Ordering::Relaxed);
    let name = format!("mw-mover-{}-{shot}.png", std::process::id());
    let path = std::env::temp_dir().join(name);
    let frame = Frame {
        eye: glam::DVec3::new(x as f64 + 8., 6., 6.),
        forward: Vec3::Z,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.grid_writer();
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::fs::File::open(&path).expect("截图");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("PNG");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("像素");
    let _ = std::fs::remove_file(path);
    let step = info.color_type.samples();
    let columns: Vec<_> = pixels[..info.buffer_size()]
        .chunks_exact(step)
        .enumerate()
        .filter(|(_, p)| i32::from(p[0]) > 2 * i32::from(p[1]).max(i32::from(p[2])) + 20)
        .map(|(i, _)| (i as u32 % info.width) as f64)
        .collect();
    let mean = columns.iter().sum::<f64>() / columns.len().max(1) as f64;
    (columns.len(), mean)
}

fn check(x: i64) {
    let Some(mut r) = renderer(x) else { return };
    // 先画一帧，渲染原点挪到位。
    assert_eq!(red(&mut r, x).0, 0, "还没有模型");
    let set = |r: &mut Renderer, seen: &[ChunkMesh], unseen: &[ChunkMesh]| {
        let (v, device) = r.voxels().expect("区块");
        v.set_dynamic(device, seen);
        v.set_unseen(device, unseen);
    };
    // 相机朝 +Z，右手边是 -X。
    let [left, right] = [10.5, 5.5].map(|dx| body(x, Vec3::new(dx, 6., 3.)));
    set(&mut r, &left, &[]);
    let seen = red(&mut r, x);
    assert!(seen.0 > 200, "镜子里没有相机背后的模型：{seen:?}");
    set(&mut r, &[], &left);
    let unseen = red(&mut r, x);
    assert_eq!(seen, unseen, "主画面不画的自己也要一样映出来");
    set(&mut r, &[], &right);
    let moved = red(&mut r, x);
    assert!(
        moved.1 > unseen.1 + 40.,
        "倒影没跟着动：{unseen:?} {moved:?}"
    );
    // 方块拼成的载具：同一块板靠摆放挪到那里，结果一样。
    set(&mut r, &[], &[]);
    let (v, device) = r.voxels().expect("区块");
    let id = SpaceId(7);
    v.upload_space(device, id, &body(0, Vec3::new(0., 6., 0.)));
    let at = glam::DVec3::new(x as f64 + 10.5, 0., 3.);
    v.place_space(
        device,
        id,
        Placement {
            at,
            ..Placement::REST
        },
        true,
    );
    assert_eq!(red(&mut r, x), unseen, "载具没有倒影");
    let (v, _) = r.voxels().expect("区块");
    v.remove_space(id);
    set(&mut r, &[], &left);
    r.set_tracing(Tracing::OFF);
    assert_eq!(red(&mut r, x).0, 0, "关掉以后不该再找");
    r.set_tracing(Tracing::default());
    set(&mut r, &[], &[]);
    assert_eq!(red(&mut r, x).0, 0, "模型走了倒影还在");
}

#[test]
fn a_mirror_shows_models_behind_the_camera_and_the_unseen_self() {
    check(0);
}

#[test]
fn reflections_and_shadows_follow_the_render_origin() {
    check(AFAR);
}
