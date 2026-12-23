//! 镜头在云层里：几格外的墙不会被整片云盖住，载具里面没有云，露天远一些的墙前面照常有。
//! 没有能离屏渲染的设备时自动跳过。
use glam::{DQuat, DVec3, Vec3};
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::sky::DayCycle;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart, Placement, SpaceId};

const SIZE: [u32; 2] = [120, 80];
/// 区块 `[0, 17, 0]` 正中的高度，在云层里。
const EYE: Vec3 = Vec3::new(8., 280., 8.);
/// 云从零飘到这些秒，头顶换几片不同的云。
const DRIFTS: [f64; 6] = [0., 900., 2100., 4000., 7000., 11000.];

/// 正前方的一堵墙，离镜头 `away` 格，四周露出一圈天：看不见天时渲染器不画云。
fn wall(key: [i32; 3], away: f32) -> ChunkMesh {
    let z = 8. - away;
    let vertex = |[x, y]: [f32; 2]| ChunkVertex {
        pos: [x, y, z],
        normal: 4,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    };
    let (low, high) = (8. - away * 0.55, 8. + away * 0.55);
    let corners = [[low, low], [high, low], [high, high], [low, high]];
    let opaque = MeshPart {
        vertices: corners.map(vertex).to_vec(),
        indices: [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].to_vec(),
    };
    ChunkMesh {
        key: key.map(i64::from),
        revision: 1,
        opaque,
        ..Default::default()
    }
}

/// 云飘过去时，墙上同一个像素最多变多少，取画面正中一块的平均。
fn change(away: f32, aboard: bool) -> Option<f32> {
    let mut r = Renderer::offscreen(SIZE, false).ok()?;
    let pack = ShaderPack::load(None, Tier::Top);
    let used = r.enable_voxels(&TileSet::placeholder(4), &pack);
    assert_eq!(used.expect("着色器包"), pack.origin);
    let (v, device) = r.voxels().expect("区块");
    // 曝光跟着四周的天变，会混进墙的亮度里。
    v.effects = Effects::ALL
        .without(Effects::EXPOSURE)
        .without(Effects::BLOOM);
    // 阴天整层都是云，镜头一定在云里。
    let mut sky = DayCycle::new(0.6).state();
    sky.overcast = 1.;
    v.sky_override = Some(sky);
    if aboard {
        // 格子里的墙在 `[0, 0, 0]`，摆到和静止的墙同一处。
        v.upload_space(device, SpaceId(1), &[wall([0, 0, 0], away)]);
    } else {
        v.upload(device, &[wall([0, 17, 0], away)]);
    }
    let path = std::env::temp_dir().join(format!(
        "mw-cloud-in-{}-{away}-{aboard}.png",
        std::process::id()
    ));
    let mut shots = Vec::new();
    for drift in DRIFTS {
        // 头几帧还没有载具的范围。
        for _ in 0..3 {
            let (v, device) = r.voxels().expect("区块");
            v.set_cloud_clock(drift, true);
            if aboard {
                let place = Placement {
                    at: DVec3::new(0., 272., 0.),
                    turn: DQuat::IDENTITY,
                };
                v.place_space(device, SpaceId(1), place, false);
            }
            let frame = Frame {
                up: Vec3::Y,
                eye: EYE.into(),
                forward: Vec3::NEG_Z,
                seconds: 1.,
                landscape: &[],
                structures: &[],
                revision: 1,
                moving: &[],
                fov: 70.,
                far: 0.,
            };
            let ctx = egui::Context::default();
            let output = ctx.run_ui(Default::default(), |_| {});
            r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
        }
        let file = std::fs::File::open(&path).expect("截图");
        let mut reader = png::Decoder::new(file).read_info().expect("PNG");
        let mut data = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut data).expect("PNG");
        shots.push(data);
    }
    let _ = std::fs::remove_file(&path);
    let spread = |i: usize| {
        let values = shots.iter().map(|s| f32::from(s[i]));
        values.clone().fold(0., f32::max) - values.fold(255., f32::min)
    };
    let [w, h] = SIZE.map(|v| v as usize);
    let bytes = shots[0].len() / (w * h);
    let middle =
        (h * 3 / 8..h * 5 / 8).flat_map(|y| (w * 3 / 8..w * 5 / 8).map(move |x| y * w + x));
    let values: Vec<f32> = middle
        .flat_map(|p| (0..3).map(move |c| p * bytes + c))
        .map(spread)
        .collect();
    Some(values.iter().sum::<f32>() / values.len() as f32)
}

#[test]
fn clouds_stay_out_of_a_cabin_and_off_the_wall_in_front() {
    let Some(open) = change(7.5, false) else {
        return;
    };
    let cabin = change(7.5, true).expect("已经有设备");
    let close = change(1.5, false).expect("已经有设备");
    eprintln!("露天 {open}，舱里 {cabin}，贴着墙 {close}");
    assert!(open > 6., "镜头该在云里，墙前面却没有云：{open}");
    assert!(cabin < 1.5, "云飘进了载具里：{cabin}");
    assert!(close < open * 0.5, "几格外的墙被整片云盖住：{close}");
}
