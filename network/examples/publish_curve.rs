//! 联机与熔炼规则的规模曲线。`network_publish`：每刻把 N 个生物的位姿增量编码入帧并供客户端追赶；
//! `furnaces`：N 座熔炉逐刻推进熔炼规则，不含服务端的补算调度。
//! cargo run --release --locked --example publish_curve -- [--ticks 400] [--out 文件.json]
//! 输出的 `cases` 条目与根工作区 `scale_curve` 同形，统计由 `tools/` 下的脚本完成。
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code)]
mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod furnaces;
    pub(super) mod tick;
}

use scale_curve::alloc;
use scale_curve::furnaces::Furnaces;
use scale_curve::tick::{case_json, report_json, tier, Plan, Tier};

use mw_network::sync::{ActorPublication, MAX_REPLY_BYTES};
use mw_runtime::{ActorDelta, ActorPose, NameTable};

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

type Case = (
    &'static str,
    &'static str,
    &'static str,
    fn(usize, Plan) -> Tier,
);

const SIZES: [usize; 3] = [1_000, 10_000, 40_000];
const CASES: [Case; 2] = [
    (
        "network_publish",
        "actors",
        "单帧受协议体积上限限制，十万个增量单批会被拒绝（TooLarge）；默认上限 4 万，分片发布见 1073。",
        |n, plan| tier(n, plan, scene, step, |s| s.digest),
    ),
    ("furnaces", "furnaces", "", |n, plan| {
        tier(n, plan, Furnaces::build, Furnaces::step, Furnaces::digest)
    }),
];

struct Scene {
    publication: ActorPublication,
    deltas: Vec<ActorDelta>,
    digest: u64,
}

fn scene(n: usize) -> Scene {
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
    Scene {
        publication,
        deltas,
        digest: 0,
    }
}

// 一刻：发布一批增量，再按预算组装一份追赶回复。帧长与修订号混入摘要。
fn step(s: &mut Scene) {
    let p = &mut s.publication;
    let frame = p.publish_deltas(&s.deltas).unwrap().unwrap();
    let have = p.revision().saturating_sub(1);
    let reply = p.updates_within(2, have, MAX_REPLY_BYTES).unwrap();
    let mark = ((frame.len() as u64) << 32) ^ p.revision() ^ reply.len() as u64;
    s.digest = s.digest.rotate_left(7) ^ mark;
}

fn main() {
    let (mut warmup, mut ticks, mut out) = (40_usize, 400_usize, None);
    let (mut min_n, mut max_n) = (0_usize, usize::MAX);
    let (mut time_only, mut only) = (false, None::<String>);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().unwrap().parse::<usize>().unwrap();
        match arg.as_str() {
            "--warmup" => warmup = number(),
            "--ticks" => ticks = number(),
            "--max-n" => max_n = number(),
            "--min-n" => min_n = number(),
            "--time-only" => time_only = true,
            "--full" => {} // 不追加档位，只为与其他工作区的参数一致。
            "--list" => {
                for (name, unit, ..) in CASES {
                    println!("{name} {unit} {SIZES:?} full+[]");
                }
                return;
            }
            "--only" => only = args.next(),
            "--out" => out = args.next(),
            _ => panic!("unknown option {arg}"),
        }
    }
    let plan = Plan {
        warmup,
        ticks,
        time_only,
    };
    let picked = |name: &str| {
        only.as_ref()
            .is_none_or(|o| o.split(',').any(|x| x == name))
    };
    let cases: Vec<String> = CASES
        .iter()
        .filter(|(name, ..)| picked(name))
        .map(|(name, unit, note, run)| {
            let sizes = SIZES.into_iter().filter(|n| (min_n..=max_n).contains(n));
            let tiers: Vec<_> = sizes.map(|n| run(n, plan)).collect();
            case_json(name, unit, note, &tiers)
        })
        .collect();
    let json = report_json(&cases);
    match out {
        Some(path) => std::fs::write(path, json).unwrap(),
        None => println!("{json}"),
    }
}
