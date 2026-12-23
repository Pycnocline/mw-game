//! 会转的大环：量主线程多花多少时间，并出几张图。
//! 用法：`cargo run --release -p mw-graphics --example moving_ring -- [输出目录] [base|low|high|top]`
//!
//! 环的中线半径 76、厚 12、宽 33，与熔星炉的重力环同样大小；另有三十和一百个小格子当载具。
//! 只量处理器这边（摆放、选区块、写缓冲、录命令、提交）。显卡耗时要在真机上看。
use glam::{DQuat, DVec3, Vec3};
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    textures::TileSet,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{vertex::ChunkVertex, ChunkMesh, Placement, SpaceId};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const RING: SpaceId = SpaceId(0);
const CENTRE: DVec3 = DVec3::new(0., 96., 0.);
const NORMALS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 环上的方块，返回贴图编号。每隔一段换一种颜色，看得出在转。
fn ring([x, y, z]: [i32; 3]) -> Option<u16> {
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let off = fx.hypot(fy) - 76.4;
    let inside = off.abs() <= 6. && (-16..=16).contains(&z);
    let part = (fy.atan2(fx) / std::f32::consts::TAU * 24.).floor() as i32;
    let rib = z.abs() == 16 || z % 8 == 0 && off < -5.;
    inside.then_some(if rib {
        3
    } else {
        1 + part.rem_euclid(2) as u16
    })
}

/// 一辆 20×10×20 的空心车。
fn car([x, y, z]: [i32; 3]) -> Option<u16> {
    let within = (-10..10).contains(&x) && (0..10).contains(&y) && (-10..10).contains(&z);
    let cabin = (-8..8).contains(&x) && (2..8).contains(&y) && (-8..8).contains(&z);
    (within && !cabin).then_some(3)
}

/// 平地，中间一根柱子。
fn land([x, y, z]: [i32; 3]) -> Option<u16> {
    let pole = x.abs() < 5 && z.abs() < 5 && y < 60;
    (y < 0 || pole).then_some(if y < 0 { 0 } else { 2 })
}

/// 把范围里的方块做成区块网格，每个露出来的面一个四边形。返回网格和方块数。
fn build(reach: [i32; 3], at: fn([i32; 3]) -> Option<u16>) -> (Vec<ChunkMesh>, usize) {
    let mut out: BTreeMap<[i32; 3], ChunkMesh> = BTreeMap::new();
    let mut count = 0;
    let [rx, ry, rz] = reach;
    for (x, y, z) in
        (-rx..rx).flat_map(|x| (-ry..ry).flat_map(move |y| (-rz..rz).map(move |z| (x, y, z))))
    {
        let Some(tile) = at([x, y, z]) else { continue };
        count += 1;
        let key = [x, y, z].map(|v| v.div_euclid(16));
        let local = Vec3::from([x, y, z].map(|v| v.rem_euclid(16) as f32));
        for (side, n) in NORMALS.iter().enumerate() {
            if at([x + n[0], y + n[1], z + n[2]]).is_some() {
                continue;
            }
            let mesh = out.entry(key).or_insert_with(|| ChunkMesh {
                key: key.map(i64::from),
                revision: 1,
                ..Default::default()
            });
            let n = Vec3::from(n.map(|v| v as f32));
            let u = [Vec3::Y, Vec3::Z, Vec3::X][side / 2];
            let v = n.cross(u);
            let base = mesh.opaque.vertices.len() as u32;
            for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                mesh.opaque.vertices.push(ChunkVertex {
                    pos: (local + (Vec3::ONE + n + u * a + v * b) * 0.5).to_array(),
                    normal: side as u8,
                    u: u8::from(a > 0.),
                    v: u8::from(b > 0.),
                    tile,
                    block_light: 0,
                    sky_light: 255,
                    ao: 0,
                    flags: 0,
                });
            }
            let quad = [0, 1, 2, 0, 2, 3].map(|i| base + i);
            mesh.opaque.indices.extend(quad);
        }
    }
    (out.into_values().collect(), count)
}

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(4);
    let colours = [
        [104, 140, 84],
        [150, 156, 168],
        [92, 104, 130],
        [196, 150, 80],
    ];
    for (layer, c) in set.layers.iter_mut().zip(colours) {
        let edge = (layer.len() as f32 / 4.).sqrt() as usize;
        for (i, px) in layer.chunks_mut(4).enumerate() {
            let rim = i % edge == 0 || i / edge == 0;
            for k in 0..3 {
                px[k] = if rim { c[k] - 30 } else { c[k] };
            }
            px[3] = 255;
        }
    }
    set
}

/// 第 `step` 步的摆放：环转 `step` 步，载具绕着柱子开。
fn arrange(r: &mut Renderer, cars: u32, step: u32) {
    let (v, device) = r.voxels().expect("区块");
    let angle = f64::from(step) * std::f64::consts::TAU / (120. * 60.);
    let ring = Placement {
        at: CENTRE,
        turn: DQuat::from_rotation_z(angle),
    };
    v.place_space(device, RING, ring, false);
    for i in 0..cars {
        let turn = DQuat::from_rotation_y(f64::from(i) * 0.21 + angle * 8.);
        let away = 40. + f64::from(i % 3) * 26.;
        let at = turn * DVec3::X * away;
        v.place_space(device, SpaceId(i + 1), Placement { at, turn }, false);
    }
}

fn draw(r: &mut Renderer, file: Option<&Path>) -> f32 {
    let eye = Vec3::new(70., 60., 150.);
    let frame = Frame {
        eye: eye.into(),
        forward: (Vec3::new(0., 78., 0.) - eye).normalize(),
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 600.,
    };
    let ctx = egui::Context::default();
    let ui = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, ui, file).expect("绘制");
    let times = r.draw_times();
    times.scene + times.submit
}

fn middle(mut v: Vec<f32>) -> [f32; 2] {
    v.sort_by(f32::total_cmp);
    [v[v.len() / 2], v[v.len() * 95 / 100]]
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap_or("moving-ring".into()));
    let tier = match args.next().as_deref() {
        Some("base") => Tier::Baseline,
        Some("low") => Tier::Low,
        Some("top") => Tier::Top,
        _ => Tier::High,
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut r = Renderer::offscreen([960, 540], false)?;
    r.keep_offscreen_target();
    r.enable_voxels(&tiles(), &ShaderPack::builtin_for(tier))?;
    let (ground, _) = build([160, 64, 160], land);
    let (hoop, blocks) = build([88, 88, 24], ring);
    let (body, car_blocks) = build([16, 16, 16], car);
    println!(
        "环 {blocks} 块、{} 个区块；载具每辆 {car_blocks} 块",
        hoop.len()
    );
    let (v, device) = r.voxels().expect("区块");
    v.fog = [500., 900.];
    v.upload(device, &ground);
    for i in 0..60 {
        draw(&mut r, None);
        if i == 0 {
            r.wait_idle()?;
        }
    }
    let rounds = 120;
    let run = |name: &str, r: &mut Renderer, cars: Option<u32>, still: bool| {
        let mut step = 0;
        let costs = (0..rounds).map(|_| {
            let start = std::time::Instant::now();
            if let Some(cars) = cars {
                step += u32::from(!still);
                arrange(r, cars, step);
            }
            let placed = start.elapsed().as_secs_f32() * 1000.;
            let ms = placed + draw(r, None);
            r.wait_idle().expect("等显卡");
            ms
        });
        let [mid, high] = middle(costs.collect());
        println!("{name}：中位 {mid:.3} 毫秒，95% {high:.3} 毫秒");
    };
    run("没有会动的格子", &mut r, None, true);
    let (v, device) = r.voxels().expect("区块");
    v.upload_space(device, RING, &hoop);
    run("一座环，停着", &mut r, Some(0), true);
    run("一座环，在转", &mut r, Some(0), false);
    let (v, device) = r.voxels().expect("区块");
    (1..=30).for_each(|i| v.upload_space(device, SpaceId(i), &body));
    run("环和三十辆载具，停着", &mut r, Some(30), true);
    run("环和三十辆载具，都在动", &mut r, Some(30), false);
    let (v, device) = r.voxels().expect("区块");
    (31..=100).for_each(|i| v.upload_space(device, SpaceId(i), &body));
    run("环和一百辆载具，停着", &mut r, Some(100), true);
    run("环和一百辆载具，都在动", &mut r, Some(100), false);
    let (v, _) = r.voxels().expect("区块");
    (31..=100).for_each(|i| v.remove_space(SpaceId(i)));
    for (i, step) in [0, 300, 600].into_iter().enumerate() {
        arrange(&mut r, 30, step);
        for _ in 0..5 {
            draw(&mut r, None);
        }
        draw(&mut r, Some(&dir.join(format!("{i}.png"))));
    }
    println!("已写入 {}", dir.display());
    Ok(())
}
