//! 联机侧内存斜率短测：固定游戏刻预算，按存活字节斜率判断是否随时间上涨。
//! 正常门禁（应平稳）：生物增量发布帧（有界队列）、接收端沿漫游路径跟踪并淘汰区块修订链。
//! 检测器自检（负样例，应报上涨）：只增不淘汰的接收端，只用来验证检测器本身。
//! cargo run --release --locked --example mem_slope -- --check
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code)]
mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod slope;
}

use scale_curve::alloc;
use scale_curve::slope;

use mw_network::sync::ActorPublication;
use mw_runtime::{ActorDelta, ActorPose, NameTable};
use mw_wire::Receiver;
use mw_world::ChunkPos;
use slope::{json_line, judge, vm_rss_kb, Budget};

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

type Run = Box<dyn Fn(Budget) -> slope::Series>;

const LIMIT_PER_1K: f64 = 16.0 * 1024.0;

fn publication_frames(b: Budget) -> slope::Series {
    let kinds = NameTable::from_names(vec!["base:air".into(), "base:sheep".into()]).unwrap();
    let mut p = ActorPublication::new(&kinds).unwrap();
    let deltas: Vec<_> = (0..100u64)
        .map(|id| ActorDelta::Moved {
            id,
            pose: ActorPose {
                pos_mm: [id as i32, 0, 0],
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            },
        })
        .collect();
    b.run(|_| {
        p.publish_deltas(&deltas).unwrap();
    })
}

fn full(pos: ChunkPos) -> mw_wire::ChunkFull {
    mw_wire::ChunkFull {
        pos,
        rev: 1,
        chunk: mw_world::Chunk::filled(mw_world::AIR),
    }
}

// 玩家沿一条线走，每刻进入一个新区块；`keep` 为窗口内保留的区块数，None 表示从不淘汰。
fn receiver_roam(b: Budget, keep: Option<i32>) -> slope::Series {
    let mut r = Receiver::default();
    b.run(|t| {
        let x = t as i32;
        r.on_full(full(ChunkPos::new(x, 0, 0)));
        r.take_ready();
        if let Some(keep) = keep {
            r.forget(ChunkPos::new(x - keep, 0, 0));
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
    let cases: [(&str, bool, Run); 3] = [
        ("publication_frames", false, Box::new(publication_frames)),
        (
            "receiver_roam_forget",
            false,
            Box::new(|b| receiver_roam(b, Some(64))),
        ),
        (
            "probe_receiver_no_forget",
            true,
            Box::new(|b| receiver_roam(b, None)),
        ),
    ];
    let (mut lines, mut failed) = (Vec::new(), false);
    for (name, expect, run) in cases {
        let v = judge(&run(b), LIMIT_PER_1K);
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
