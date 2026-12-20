//! `--time-scale` 压测摘要（仅 `stress` 特性）。加速只靠多推进游戏拍，不改模拟规则，
//! 也不进存档；这里只管开系统级计时，并在运行结束时把吞吐与分系统耗时写到标准错误。
//!
//! 摘要只给“每秒推进的机器步数”和各系统耗时，不折算“等效多少台”：加速测不到内存与
//! 缓存压力、随台数增长的开销，事件驱动的工厂加速后也可能低于线性放大。

use crate::args::Options;
use mw_runtime::World;
use mw_telemetry::Telemetry;
use std::time::Duration;

/// 压测时确保系统级计时已开，不改变用户用 `--hotspots` 指定的抽样间隔。
#[cfg(feature = "stress")]
pub(super) fn start(hub: &Telemetry, opts: &Options) {
    if opts.time_scale > 1 && opts.hotspots.is_none() {
        hub.hotspots().set_enabled(true);
    }
}

/// 未开 `stress` 特性时什么也不做。
#[cfg(not(feature = "stress"))]
pub(super) fn start(_hub: &Telemetry, _opts: &Options) {}

/// 输出压测摘要；`first_tick` 为回放开始时的绝对拍号。
#[cfg(feature = "stress")]
pub(super) fn summary(
    world: &World,
    hub: &Telemetry,
    opts: &Options,
    first_tick: u64,
    wall: Duration,
) {
    if opts.time_scale <= 1 {
        return;
    }
    let ticks = world.now_ms() / u64::from(crate::TICK_MS) - first_tick;
    let machines = world
        .snapshot::<mw_mod_machine::MachineSnapshot>()
        .map_or(0, |(_, s)| s.machines.len() as u64);
    let secs = wall.as_secs_f64().max(1e-9);
    eprintln!(
        "stress time_scale={} ticks={ticks} wall_ms={:.1} ticks_per_s={:.1} machines={machines} machine_steps_per_s={:.0}",
        opts.time_scale,
        secs * 1e3,
        ticks as f64 / secs,
        (machines * ticks) as f64 / secs,
    );
    let report = hub.hotspots().report(opts.hotspots_top);
    for s in report["systems"].as_array().into_iter().flatten() {
        eprintln!(
            "stress system={} total_ms={:.3} calls={} share={:.3}",
            s["system"].as_str().unwrap_or("?"),
            s["total_ms"].as_f64().unwrap_or(0.0),
            s["calls"].as_u64().unwrap_or(0),
            s["share"].as_f64().unwrap_or(0.0),
        );
    }
}

/// 未开 `stress` 特性时什么也不做。
#[cfg(not(feature = "stress"))]
pub(super) fn summary(_: &World, _: &Telemetry, _: &Options, _: u64, _: Duration) {}
