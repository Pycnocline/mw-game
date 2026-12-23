//! 同一个世界，现在的单机与“本地服务器加客户端”各跑一遍，比每帧耗时、铺满时间和内存。
//! 默认忽略。每次只跑一种，免得互相影响内存：
//! `HOST=game|local HOST_VIEW=8 HOST_SECS=30 [HOST_WORLD=存档目录] \
//!  cargo test --release -p mw-net --test host_compare -- --ignored --nocapture`
//!
//! 给 `HOST_WORLD` 时用那份存档的副本，否则现建一个。不含画面，只算主线程的游戏逻辑。
mod host_yard;

use glam::Vec2;
use host_yard::Host;
use mw_network::authority::create_world;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SEED: i64 = 123;
const FRAME: Duration = Duration::from_micros(16_667);

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    let set = std::env::var(name).ok();
    set.and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn status(key: &str) -> f64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = text.lines().find(|l| l.starts_with(key));
    let kib = line.and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok());
    kib.unwrap_or(0.) / 1024.
}

/// 本进程至今用掉的处理器时间，秒。
fn cpu() -> f64 {
    let text = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let rest = text.rsplit(')').next().unwrap_or_default();
    let field = |n| rest.split_whitespace().nth(n)?.parse::<f64>().ok();
    (field(11).unwrap_or(0.) + field(12).unwrap_or(0.)) / 100.
}

fn spread(what: &str, mut v: Vec<f64>) {
    if v.is_empty() {
        println!("  {what}：没有样本");
        return;
    }
    v.sort_by(f64::total_cmp);
    let at = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    println!(
        "  {what}：均值 {mean:.2}，中位 {:.2}，P99 {:.2}，最大 {:.2} 毫秒（{} 次）",
        at(0.5),
        at(0.99),
        at(1.),
        v.len()
    );
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let next = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &next);
        } else {
            std::fs::copy(entry.path(), next).unwrap();
        }
    }
}

#[test]
#[ignore = "手动对比两种宿主"]
fn host_compare() {
    let kind: String = env("HOST", "game".into());
    let secs: u64 = env("HOST_SECS", 30);
    let view: i32 = env("HOST_VIEW", 8);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    match std::env::var_os("HOST_WORLD") {
        Some(from) => copy_tree(&PathBuf::from(from), &dir),
        None => drop(create_world(&dir, SEED).unwrap()),
    }
    let cfg = StreamConfig {
        radius_h: view,
        radius_v: env("HOST_VIEW_V", 4),
        ..Default::default()
    };
    let base = status("VmRSS");
    let opened = Instant::now();
    let (mut host, mut game) = if kind == "local" {
        let (host, game) = Host::open(&dir, cfg);
        (Some(host), game)
    } else {
        (None, VoxelGame::open(Some(dir), SEED, cfg).unwrap())
    };
    println!(
        "== {kind} 视距 {view}，打开 {:.0} 毫秒",
        opened.elapsed().as_secs_f64() * 1e3
    );

    // 先站着等铺满：两秒没有新区块就算满了。
    let (mut most, mut grew) = (0, Instant::now());
    let mut full = 0.;
    let (mut load, mut walk) = (Vec::new(), Vec::new());
    let mut walking: Option<(Instant, f64)> = None;
    let mut last = Instant::now();
    let mut dug = 0;
    loop {
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        if let Some(host) = &mut host {
            host.before(&mut game);
        }
        let mut input = FrameInput::default();
        if let Some((since, _)) = walking {
            let t = since.elapsed().as_secs_f32();
            input.mouse_delta = Vec2::new(0.4 * dt / game.player().cfg.sensitivity, 0.);
            input.movement = MoveInput {
                forward: 1.,
                sprint: true,
                jump: t % 2. < 0.1,
                ..Default::default()
            };
            if t > (dug + 1) as f32 {
                dug += 1;
                if let Some(host) = &mut host {
                    host.dig(&game, dug);
                }
            }
        }
        game.frame(&input, dt);
        if let Some(host) = &mut host {
            host.after(&game);
        }
        let ms = last.elapsed().as_secs_f64() * 1e3;
        match walking {
            None => {
                load.push(ms);
                let now = game.loaded_chunks().len();
                if now > most {
                    (most, grew) = (now, Instant::now());
                    full = opened.elapsed().as_secs_f64();
                }
                if most > 0 && grew.elapsed() > Duration::from_secs(2) {
                    println!(
                        "  铺满 {most} 块用 {full:.2} 秒，内存 {:.0} MB（起点 {base:.0}）",
                        status("VmRSS")
                    );
                    walking = Some((Instant::now(), cpu()));
                }
                assert!(opened.elapsed() < Duration::from_secs(120), "两分钟没铺满");
            }
            Some((since, before)) => {
                walk.push(ms);
                if since.elapsed() > Duration::from_secs(secs) {
                    let used = (cpu() - before) / since.elapsed().as_secs_f64();
                    println!("  走动期间平均占 {used:.2} 个核");
                    break;
                }
            }
        }
        std::thread::sleep(FRAME.saturating_sub(last.elapsed()));
    }
    spread("铺世界时每帧", load);
    spread("走动时每帧", walk);
    println!(
        "  结束时 {} 块，内存 {:.0} MB，峰值 {:.0} MB",
        game.loaded_chunks().len(),
        status("VmRSS"),
        status("VmHWM")
    );
    if let Some(host) = &mut host {
        spread(
            "服务端每拍",
            std::mem::take(&mut *host.ticks.lock().unwrap()),
        );
        spread("挖一格到确认", std::mem::take(&mut host.acks));
        println!("  没回的操作 {}", host.sent.len());
    }
}
