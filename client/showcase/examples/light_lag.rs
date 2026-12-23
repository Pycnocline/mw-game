//! 展示世界载入或飞行时，区块先以多暗的样子上屏、多久才变成最终亮度。
//! cargo run --release --locked -p mw-showcase --example light_lag -- --world DIR/world [--speed 40]
//! 按 60 帧每秒推进，模拟时钟不走。存档先复制到临时目录再打开，原档不会被改动。

use glam::Vec3;
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, vertex::NORMALS, ChunkMesh};
use mw_showcase::ctx;
use mw_stream::StreamConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 厂区上空，朝下能看到远处一大片机器。
const CAMERA: Vec3 = Vec3::new(864., 85., 322.);
const FRAME: Duration = Duration::from_micros(16_667);
/// 近处的界线（区块，水平）。
const NEAR: i32 = 5;

struct Options {
    world: PathBuf,
    radius: i32,
    threads: usize,
    /// 载入完成后沿 x 方向飞行的速度（格每秒），0 为只测载入。
    speed: f32,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        world: PathBuf::new(),
        radius: 12,
        threads: 3,
        speed: 0.,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} 缺少参数"))?;
        let bad = || format!("{flag} 需要数字");
        match flag.as_str() {
            "--world" => o.world = value.into(),
            "--radius-h" => o.radius = value.parse().map_err(|_| bad())?,
            "--threads" => o.threads = value.parse().map_err(|_| bad())?,
            "--speed" => o.speed = value.parse().map_err(|_| bad())?,
            _ => return Err(format!("未知选项 {flag}")),
        }
    }
    if !o.world.join("world.txt").is_file() {
        return Err("--world 需要指定展示存档目录（含 world.txt）".into());
    }
    if !(2..=32).contains(&o.radius) || !(1..=64).contains(&o.threads) {
        return Err("radius-h 2..32，threads 1..64".into());
    }
    Ok(o)
}

/// 复制存档根目录下的文件。退出时游戏会写盘，不能指向原档。
fn copy(src: &Path) -> std::io::Result<PathBuf> {
    let dst = std::env::temp_dir().join(format!("mw-light-lag-{}", std::process::id()));
    std::fs::create_dir(&dst)?;
    for entry in std::fs::read_dir(src)? {
        let e = entry?;
        if e.file_type()?.is_file() {
            std::fs::copy(e.path(), dst.join(e.file_name()))?;
        }
    }
    Ok(dst)
}

/// 一次上屏：时刻（毫秒）与朝上的面的顶点亮度均值。远近层级切换会增减侧面，不计侧面才可比。
type Shown = BTreeMap<[i32; 3], Vec<(f64, f64)>>;

fn brightness(m: &ChunkMesh) -> f64 {
    let all = m.opaque.vertices.iter().chain(&m.translucent.vertices);
    let all = all.filter(|v| NORMALS[v.normal as usize][1] > 0);
    let (sum, n) = all.fold((0u64, 0u64), |(s, n), v| {
        (s + u64::from(v.block_light.max(v.sky_light)), n + 1)
    });
    sum as f64 / n.max(1) as f64
}

fn percentile(sorted: &[f64], p: usize) -> f64 {
    sorted[(sorted.len() - 1) * p / 100]
}

/// 比最终亮度暗四成以上算“还没亮”。本来就暗的区块（地下）不计。
fn report(name: &str, shown: &Shown, near: Option<i32>) {
    let (mut chunks, mut dark_first, mut dark_ms, mut last) = (0, 0, 0., 0f64);
    let center = CAMERA.as_ivec3() / 16;
    for (key, list) in shown {
        let far = (key[0] - center.x).abs().max((key[2] - center.z).abs());
        let end = list.last().map_or(0., |l| l.1);
        if near.is_some_and(|n| far > n) || end < 40. {
            continue;
        }
        chunks += 1;
        for (i, &(at, level)) in list.iter().enumerate() {
            if level >= end * 0.6 {
                continue;
            }
            // 末项等于最终亮度，走到这里一定还有下一次上屏。
            let until = list[i + 1].0;
            dark_first += usize::from(i == 0);
            dark_ms += until - at;
            last = last.max(until);
        }
    }
    println!(
        "{name}: chunks={chunks} dark_first={dark_first} mean_dark_ms={:.0} last_dark_ms={last:.0}",
        dark_ms / chunks.max(1) as f64
    );
}

fn drive(game: &mut VoxelGame, o: &Options, fly: f32) -> Result<(), String> {
    let start = Instant::now();
    let mut shown = Shown::new();
    let (mut frames, mut streamer) = (Vec::new(), Vec::new());
    let mut quiet = 0;
    while quiet < 3 {
        let t = Instant::now();
        let at = start.elapsed().as_secs_f32();
        if fly > 0. && at < 5. {
            game.teleport(CAMERA + Vec3::X * o.speed * at);
        }
        let out = game.frame(&FrameInput::default(), 0.);
        frames.push(t.elapsed().as_secs_f64() * 1e3);
        let lap = game.step_times().iter().find(|s| s.0 == "streamer");
        streamer.push(lap.map_or(0., |s| s.1.as_secs_f64() * 1e3));
        let now = start.elapsed().as_secs_f64() * 1e3;
        for m in &out.meshes {
            shown
                .entry(m.key.map(|v| i32::try_from(v).unwrap()))
                .or_default()
                .push((now, brightness(m)));
        }
        let settled = game.stream_is_idle() && !game.teleporting() && at >= fly;
        quiet = if settled { quiet + 1 } else { 0 };
        if at > 120. {
            return Err("等待区块加载超时".into());
        }
        std::thread::sleep(FRAME.saturating_sub(t.elapsed()));
    }
    println!(
        "settled_ms={:.0} frames={}",
        start.elapsed().as_secs_f64() * 1e3,
        frames.len()
    );
    for (name, mut list) in [("frame", frames), ("streamer", streamer)] {
        list.sort_by(f64::total_cmp);
        println!(
            "{name}_ms: p50={:.2} p99={:.2} max={:.2}",
            percentile(&list, 50),
            percentile(&list, 99),
            percentile(&list, 100)
        );
    }
    report("near", &shown, Some(NEAR));
    report("all", &shown, None);
    let t = game.stream_timings();
    println!("jobs: light={} mesh={}", t.worker_jobs[1], t.worker_jobs[2]);
    Ok(())
}

fn measure(dir: &Path, o: &Options) -> Result<(), String> {
    let stream = StreamConfig {
        radius_h: o.radius,
        radius_v: 6,
        threads: o.threads,
        max_generating: o.threads * 4,
        lod: mw_stream::rings_for(o.radius, 10),
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_packs(
        &Models::default(),
        Some(dir.to_path_buf()),
        1,
        stream,
        WorldProfile::stable(),
        PackConfig::default(),
    )?;
    game.set_manual_autosave(true);
    ctx::revive(&mut game);
    ctx::hover(&mut game);
    game.teleport(CAMERA);
    println!("== 载入 radius_h={} threads={}", o.radius, o.threads);
    drive(&mut game, o, 0.)?;
    if o.speed > 0. {
        println!("== 飞行 5 秒 speed={}", o.speed);
        drive(&mut game, o, 5.)?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let o = parse()?;
    let dir = copy(&o.world).map_err(|e| e.to_string())?;
    let result = measure(&dir, &o);
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    result
}
