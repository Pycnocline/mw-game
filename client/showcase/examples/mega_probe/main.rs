//! 万台展示世界的无窗口客户端帧基准。默认计同步更新，可选快照交接，不含实际绘制、采样、读写存档。
//! cargo run --release --locked -p mw-showcase --example mega_probe -- --world DIR/world \
//!     --threads 1 --fps 60 --warmup 120 --frames 600 --radius-h 3 --radius-v 1 --x 867 --y 65 --z 376
//! 视距默认跟随生成器。复现桌面默认视距时指定 --radius-h 12 --radius-v 6。

mod overlap;
use overlap::report;
mod state;
mod traffic;
use glam::Vec3;
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_runtime::ThreadBudget;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_showcase::ctx;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CAMERA: [i32; 3] = [867, 65, 376];

struct Options {
    world: PathBuf,
    present: Option<usize>,
    threads: usize,
    fps: usize,
    warmup: usize,
    frames: usize,
    camera: [i32; 3],
    horizontal: usize,
    vertical: usize,
}

fn parse() -> Result<Options, String> {
    let mut args = std::env::args().skip(1);
    let mut o = Options {
        world: PathBuf::new(),
        present: None,
        threads: 1,
        fps: 60,
        warmup: 120,
        frames: 600,
        camera: CAMERA,
        horizontal: 3,
        vertical: 1,
    };
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} 缺少参数"))?;
        let number = || value.parse().map_err(|_| format!("{flag} 需要整数"));
        match flag.as_str() {
            "--world" => o.world = value.into(),
            "--threads" => o.threads = number()?,
            "--warmup" => o.warmup = number()?,
            "--frames" => o.frames = number()?,
            "--present-us" => o.present = Some(number()?),
            "--fps" => o.fps = number()?,
            "--radius-h" => o.horizontal = number()?,
            "--radius-v" => o.vertical = number()?,
            "--x" | "--y" | "--z" => {
                let i = match flag.as_str() {
                    "--x" => 0,
                    "--y" => 1,
                    _ => 2,
                };
                o.camera[i] = value
                    .parse::<i32>()
                    .ok()
                    .filter(|v| v.unsigned_abs() <= 1_000_000)
                    .ok_or("坐标越界")?;
            }
            _ => return Err(format!("未知选项 {flag}")),
        }
    }
    if o.world.as_os_str().is_empty() || !o.world.join("world.txt").is_file() {
        return Err("--world 需要指定展示存档目录（含 world.txt）".into());
    }
    if !(1..=256).contains(&o.threads)
        || !(1..=1000).contains(&o.fps)
        || !(1..=1_000_000).contains(&o.frames)
        || o.warmup > 1_000_000
    {
        return Err("threads 1..256，fps 1..1000，frames 1..1000000，warmup 0..1000000".into());
    }
    if o.present.is_some_and(|us| us > 100_000) {
        return Err("展示时长超过 100000 微秒".into());
    }
    if !(1..=32).contains(&o.horizontal) || !(1..=12).contains(&o.vertical) {
        return Err("radius-h 1..32，radius-v 1..12".into());
    }
    Ok(o)
}

struct CopyDir(PathBuf);

impl CopyDir {
    // 展示世界所有状态文件都在根目录。忽略备份目录；严禁原档被退出存档覆盖。
    fn new(src: &Path) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("mw-mega-probe-{}", std::process::id()));
        fs::create_dir(&path)?;
        let copy = Self(path);
        for entry in fs::read_dir(src)? {
            let e = entry?;
            if e.file_type()?.is_file() {
                fs::copy(e.path(), copy.0.join(e.file_name()))?;
            }
        }
        Ok(copy)
    }
}

impl Drop for CopyDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("清理临时存档失败 {e}");
        }
    }
}

fn models() -> Result<Models, String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| fs::read_to_string(format!("{dir}{f}")).map_err(|e| e.to_string());
    let templates =
        Templates::parse(&read("models/templates.json")?).map_err(|e| format!("{e:?}"))?;
    Models::from_pack(&templates, &read("blocks.json")?, &mw_play::conduit_group)
        .map_err(|e| format!("{e:?}"))
}

fn load(game: &mut VoxelGame, camera: [i32; 3]) -> Result<(), String> {
    let [x, y, z] = camera;
    ctx::revive(game);
    ctx::hover(game);
    game.teleport(Vec3::new(x as f32, y as f32, z as f32));
    let start = Instant::now();
    let now = game.global_time_ms();
    let mut quiet = 0;
    let mut meshes = BTreeMap::new();
    while quiet < 3 {
        let out = game.frame(&FrameInput::default(), 0.);
        for key in out.removed {
            meshes.remove(&key);
        }
        for mesh in out.meshes {
            meshes.insert(mesh.key, mesh);
        }
        if game.stream_is_idle()
            && !game.teleporting()
            && game.block(BlockPos::new(x, y, z)).is_some()
        {
            quiet += 1;
        } else {
            quiet = 0;
        }
        if start.elapsed() > Duration::from_secs(180) {
            return Err("等待区块加载超时".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    if game.global_time_ms() != now {
        return Err("加载时世界时钟发生变化".into());
    }
    println!(
        "camera={:?} chunks={} meshes={}",
        game.player().body.pos,
        game.stats().loaded,
        meshes.len()
    );
    state::geometry(game, meshes.values(), camera)?;
    Ok(())
}

// 与游戏同样用 Duration 量化输入，向上取整后下一帧补偿尾差，避免累计差一毫秒。
fn step(elapsed: &mut Duration, target_ms: u64) -> f32 {
    let delta = Duration::from_millis(target_ms) - *elapsed;
    let mut dt = delta.as_secs_f32();
    if Duration::from_secs_f32(dt) < delta {
        dt = f32::from_bits(dt.to_bits() + 1);
    }
    *elapsed += Duration::from_secs_f32(dt);
    dt
}

fn main() -> Result<(), String> {
    let o = parse()?;
    let copy = CopyDir::new(&o.world).map_err(|e| e.to_string())?;
    let stream = StreamConfig {
        radius_h: o.horizontal as i32,
        radius_v: o.vertical as i32,
        lod: mw_stream::rings_for(o.horizontal as i32, 10),
        threads: 2,
        ..Default::default()
    };
    let budget = ThreadBudget {
        sim: o.threads,
        chunks: stream.threads,
        reserved: 1,
    };
    let mut game = VoxelGame::open_with_packs_and_budget(
        &models()?,
        Some(copy.0.clone()),
        1,
        stream,
        WorldProfile::stable(),
        PackConfig::default(),
        budget,
    )?;
    game.set_manual_autosave(true);
    let actual = game.thread_budget();
    println!(
        "requested={} sim={} industry_workers={} chunks_workers={} fps={} warmup={} frames={}",
        o.threads,
        actual.sim,
        game.industry_threads(),
        actual.chunks,
        o.fps,
        o.warmup,
        o.frames
    );
    println!("radius_h={} radius_v={}", o.horizontal, o.vertical);
    load(&mut game, o.camera)?;
    let lines = traffic::Lines::scan(&game, o.camera)?;
    state::snapshot(&mut game, "loaded", &lines, o.camera)?;
    let mut elapsed = Duration::ZERO;
    let start = game.global_time_ms();
    let target = |n: usize| n as u64 * 1000 / o.fps as u64;
    let input = FrameInput::default();
    let mut display = overlap::Display::default();
    for n in 1..=o.warmup {
        display.frame(
            &mut game,
            &input,
            step(&mut elapsed, target(n)),
            o.present,
            false,
        );
    }
    let before = state::snapshot(&mut game, "start", &lines, o.camera)?;
    let factory_clock =
        |game: &mut VoxelGame| game.industry().ok_or("未启用工厂").map(|s| s.now_ms());
    let factory_start = factory_clock(&mut game)?;
    let fixed = game.player().body.pos;
    let mut parts = BTreeMap::new();
    let mut total = Vec::with_capacity(o.frames);
    for i in 0..o.frames {
        let dt = step(&mut elapsed, target(o.warmup + i + 1));
        let timer = Instant::now();
        display.frame(&mut game, &input, dt, o.present, true);
        total.push(timer.elapsed().as_nanos() as u64);
        for &(name, t) in game.step_times() {
            parts.entry(name).or_insert_with(|| vec![0u64; o.frames])[i] += t.as_nanos() as u64;
        }
    }
    if game.global_time_ms() != start + target(o.warmup + o.frames) {
        return Err("模拟推进时长与固定输入不符".into());
    }
    // 工厂每 50 毫秒停一次，首尾两次读数各可能落后世界不到一拍。
    let ran = factory_clock(&mut game)?.saturating_sub(factory_start);
    if ran.abs_diff(target(o.warmup + o.frames) - target(o.warmup)) >= 50 {
        return Err("工场推进时长与固定输入不符".into());
    }
    if game.player().body.pos != fixed {
        return Err("计时期间机位发生移动".into());
    }
    let after = state::snapshot(&mut game, "end", &lines, o.camera)?;
    before.report(&after)?;
    report("frame", total);
    display.report();
    for (name, t) in parts {
        report(name, t);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_inputs_land_on_the_same_millisecond_at_every_rate() {
        for fps in [1, 7, 20, 30, 59, 60, 120, 144, 1000] {
            let mut elapsed = Duration::ZERO;
            let mut replay = Duration::ZERO;
            for n in 1..=12 * fps {
                let target = n * 1000 / fps;
                let dt = step(&mut elapsed, target);
                replay += Duration::try_from_secs_f32(dt).unwrap();
                assert_eq!(replay.as_millis(), u128::from(target));
            }
            assert_eq!(replay.as_millis(), 12_000);
        }
    }
}
