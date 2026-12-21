//! 服务端/模拟侧内存斜率短测：固定游戏刻预算，按存活字节斜率判断是否随时间上涨。
//! 正常门禁（应平稳）：运行中的物流世界、目录存档的区块写入与落盘。
//! 检测器自检（负样例，应报上涨）：每刻只增不减的合成探针，只用来验证检测器本身。
//! cargo run --release --locked -p mw-headless --example mem_slope -- --check
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code, missing_docs)]
mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod slope;
    pub(super) mod tick;
    pub(super) mod world_cases;
}

use scale_curve::{alloc, slope, world_cases};

use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use slope::{json_line, judge, vm_rss_kb, Budget};

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

type Run = fn(Budget) -> slope::Series;

/// 允许的每千刻存活字节增长。低于它的斜率视为噪声。
const LIMIT_PER_1K: f64 = 16.0 * 1024.0;

fn factory_world(b: Budget) -> slope::Series {
    let mut chain = world_cases::Chain::build(2_000);
    b.run(|_| {
        chain.step();
    })
}

fn dirstore_roam(b: Budget) -> slope::Series {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let dir = std::env::temp_dir().join(format!("mw-mem-slope-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(
        &dir,
        &reg,
        WorldMeta {
            seed: 7,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    let chunk = Chunk::filled(stone);
    // 每刻写一个新位置的区块并持续向外走，每 20 刻落盘，内存里的区域缓存应有上限。
    let series = b.run(|t| {
        let n = t as i32;
        store.put(
            ChunkPos::new(n % 400 - 200, (n / 400) % 4, n / 1600),
            &chunk,
        );
        if t % 20 == 0 {
            store.flush().unwrap();
        }
    });
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
    series
}

fn probe_leak(b: Budget) -> slope::Series {
    let mut kept: Vec<Vec<u8>> = Vec::new();
    let series = b.run(|_| kept.push(vec![1u8; 256]));
    std::hint::black_box(&kept);
    series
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
            "--help" | "-h" => {
                println!("mem_slope [--check] [--warmup 2000] [--ticks 12000] [--out 文件.jsonl]");
                println!("--check 在正常门禁上涨或自检探针未报上涨时以非零状态退出。");
                return;
            }
            _ => panic!("unknown option {arg}"),
        }
    }
    let cases: [(&str, bool, Run); 3] = [
        ("factory_world", false, factory_world),
        ("dirstore_roam", false, dirstore_roam),
        ("probe_leak", true, probe_leak),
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
