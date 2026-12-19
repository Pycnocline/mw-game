//! 联机发布规模曲线：服务端每刻把 N 个生物的位姿增量编码入帧并供客户端追赶。
//! cargo run --release --locked --example publish_curve -- [--steps 20] [--full] [--out 文件.json]
//! 输出的 `cases` 条目与根工作区 `scale_curve` 的 `mw-game/scale-curve/v1` 同形。
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code)]
mod scale_curve {
    pub(super) mod alloc;
}

use scale_curve::alloc;

use mw_network::sync::{ActorPublication, MAX_REPLY_BYTES};
use mw_runtime::{ActorDelta, ActorPose, NameTable};
use std::time::Instant;

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

struct Tier {
    n: usize,
    setup_ns: u64,
    median_ns: u64,
    p99_ns: u64,
    allocs: f64,
    bytes: f64,
    live: i64,
    digest: u64,
}

fn scene(n: usize) -> (ActorPublication, Vec<ActorDelta>) {
    let kinds = NameTable::from_names(vec!["base:air".into(), "base:sheep".into()]).unwrap();
    let publication = ActorPublication::new(&kinds).unwrap();
    let deltas = (0..n as u64)
        .map(|id| ActorDelta::Moved {
            id,
            pose: ActorPose {
                pos_mm: [id as i32 * 7, 64_000, id as i32 * 3],
                vel_mm_s: [100, 0, -100],
                yaw_mdeg: (id % 360_000) as i32,
            },
        })
        .collect();
    (publication, deltas)
}

// 一刻：发布一批增量，再按预算组装一份追赶回复。返回帧长与修订号混成的摘要。
fn step(p: &mut ActorPublication, deltas: &[ActorDelta]) -> u64 {
    let frame = p.publish_deltas(deltas).unwrap().unwrap();
    let have = p.revision().saturating_sub(1);
    let reply = p.updates_within(2, have, MAX_REPLY_BYTES).unwrap();
    ((frame.len() as u64) << 32) ^ p.revision() ^ reply.len() as u64
}

fn tier(n: usize, steps: usize) -> Tier {
    let start = Instant::now();
    let (mut p, deltas) = scene(n);
    let setup_ns = start.elapsed().as_nanos() as u64;
    let mut digest = 0;
    let mut times: Vec<u64> = (0..steps)
        .map(|_| {
            let t = Instant::now();
            digest = step(&mut p, &deltas);
            t.elapsed().as_nanos() as u64
        })
        .collect();
    drop((p, deltas));
    alloc::start();
    let (mut p, deltas) = scene(n);
    let before = alloc::read();
    let check = (0..steps).map(|_| step(&mut p, &deltas)).last().unwrap();
    let after = alloc::stop();
    assert_eq!(digest, check, "两轮摘要不同");
    times.sort_unstable();
    let q = |per_mille: usize| times[((steps * per_mille).div_ceil(1000)).max(1) - 1];
    Tier {
        n,
        setup_ns,
        median_ns: q(500),
        p99_ns: q(990),
        allocs: (after.allocs - before.allocs) as f64 / steps as f64,
        bytes: (after.bytes - before.bytes) as f64 / steps as f64,
        live: after.live,
        digest,
    }
}

fn main() {
    let (mut steps, mut full, mut out) = (20_usize, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--steps" => steps = args.next().unwrap().parse().unwrap(),
            "--full" => full = true,
            "--out" => out = args.next(),
            _ => panic!("unknown option {arg}"),
        }
    }
    // --full 不追加档位，只为与其他工作区的参数一致。
    let sizes = [1_000, 10_000, 40_000];
    let tiers: Vec<Tier> = sizes.iter().map(|&n| tier(n, steps)).collect();
    let rows: Vec<String> = tiers.iter().map(|t| {
        println!("network_publish n={:>7} median={:.3}ms p99={:.3}ms allocs/step={:.1}",
            t.n, t.median_ns as f64 / 1e6, t.p99_ns as f64 / 1e6, t.allocs);
        format!(r#"{{"n":{},"setup_ns":{},"step":{{"n":{steps},"median_ns":{},"p99_ns":{}}},"allocs_per_step":{},"bytes_per_step":{},"live_bytes":{},"digest":"{:016x}"}}"#,
            t.n, t.setup_ns, t.median_ns, t.p99_ns, t.allocs, t.bytes, t.live, t.digest)
    }).collect();
    let json = format!(
        r#"{{"format":"mw-game/scale-curve/v1","full":{full},"cases":[{{"name":"network_publish","unit":"actors","cap_note":"单帧受协议体积上限限制，十万个增量单批会被拒绝（TooLarge）；默认上限 4 万，分片发布见 1073。","tiers":[{}]}}]}}"#,
        rows.join(",")
    );
    match out {
        Some(path) => std::fs::write(path, json).unwrap(),
        None => println!("{json}"),
    }
}
