//! 客户端玩法侧内存斜率短测：真实游戏帧加被动生物，按存活字节斜率判断是否随时间上涨。
//! 正常门禁（应平稳）：默认关闭增量捕获；开启捕获并按周期 `drain_actor_deltas()`。
//! 检测器自检（负样例，应报上涨）：开启捕获且从不 drain，只用来验证检测器本身。
//! cargo run --release --locked -p mw-play --example mem_slope -- --check
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code)]
mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod slope;
}

use scale_curve::alloc;
use scale_curve::slope;

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use slope::{json_line, judge, vm_rss_kb, Budget};

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

const LIMIT_PER_1K: f64 = 16.0 * 1024.0;

#[derive(Clone, Copy)]
enum Capture {
    Off,
    Drained(u64),
    Never,
}

fn game_frames(b: Budget, capture: Capture) -> slope::Series {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..120 {
        g.frame(&FrameInput::default(), 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = g.player().body.pos;
    for i in 0..8 {
        let mm = [
            (feet.x * 1_000.0) as i32 + i * 1_500,
            (feet.y * 1_000.0) as i32,
            (feet.z * 1_000.0) as i32,
        ];
        g.spawn_passive_actor(mm, Residency::Persistent);
    }
    if !matches!(capture, Capture::Off) {
        g.set_actor_delta_capture(true);
    }
    b.run(|t| {
        g.frame(&FrameInput::default(), 0.05);
        if let Capture::Drained(every) = capture {
            if t % every == 0 {
                g.drain_actor_deltas();
            }
        }
    })
}

fn main() {
    let (mut check, mut out, mut b) = (false, None, Budget::DEFAULT);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--out" => out = args.next(),
            "--warmup" => b.warmup = args.next().unwrap().parse().unwrap(),
            "--ticks" => b.measure = args.next().unwrap().parse().unwrap(),
            _ => panic!("unknown option {arg}"),
        }
    }
    let cases = [
        ("actors_capture_off", false, Capture::Off),
        ("actors_capture_drained", false, Capture::Drained(20)),
        ("probe_capture_never_drained", true, Capture::Never),
    ];
    let (mut lines, mut failed) = (Vec::new(), false);
    for (name, expect, capture) in cases {
        let v = judge(&game_frames(b, capture), LIMIT_PER_1K);
        println!(
            "{name}: live/1k刻={:.0}B r2={:.3} grew={} (期望上涨={expect})",
            v.live_per_1k, v.r2, v.grew
        );
        failed |= v.grew != expect;
        lines.push(json_line(name, expect, &v, vm_rss_kb()));
    }
    if let Some(path) = out {
        std::fs::write(path, lines.join("\n") + "\n").unwrap();
    }
    if check && failed {
        eprintln!("内存斜率检查未通过");
        std::process::exit(1);
    }
}
