//! 库网规模基准：核心存取、终端存取、下单到完工，固定种子，逐次记录耗时分布。
//!
//! `cargo run --release -p mw-mod-vault --example vault_scale -- <core|net|big|jobs|soak> <规模> [次数]`
//! 规模依次是磁盘数、磁盘数、磁盘数、任务数、任务数。`big` 把所有分支接成一张网。每档单独起进程，避免互相影响内存读数。

mod crafting;

use std::hint::black_box;
use std::time::{Duration, Instant};

use mw_mod_vault::{disk_for, Network};
use mw_vault::media::{Limits, Medium, Store};
use mw_vault::terminal::Terminal;
use mw_vault::vault::Vault;
use mw_world::{BlockPos, BlockRegistry, Registry, World, WorldEvent, AIR};

const ITEM: Medium = Medium::Item;
/// 每个分支 4 块控制核、128 条通道，留 1 条给终端。
const RACKS_PER_NET: usize = 127;
/// 网络场景里每张盘的种类数，取 4 级盘的上限。
const KINDS: usize = 96;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) % n
    }
}

fn report(name: &str, scale: usize, mut t: Vec<Duration>) {
    t.sort_unstable();
    let at = |permille: usize| t[(t.len() - 1) * permille / 1000].as_secs_f64() * 1e6;
    println!(
        "{name:<14} 规模={scale:<7} 次数={:<6} P50={:>10.1}us P95={:>10.1}us P99={:>10.1}us 最大={:>10.1}us",
        t.len(),
        at(500),
        at(950),
        at(990),
        at(1000)
    );
}

/// 一次计时：交替存入与取出随机种类。
fn mixed(rounds: usize, kinds: u64, mut op: impl FnMut(bool, u32, u64)) -> Vec<Duration> {
    let mut rng = Rng(0x1083);
    (0..rounds)
        .map(|i| {
            let (key, n) = (rng.below(kinds) as u32, 1 + rng.below(64));
            let t = Instant::now();
            op(i % 2 == 0, key, n);
            t.elapsed()
        })
        .collect()
}

/// 每张 4 级盘放 10 种，种类总数是盘数的 10 倍，封顶 10 万。
fn core(disks: usize, rounds: usize) {
    let kinds = (disks as u64 * 10).min(100_000);
    let mut v = Vault::new();
    let mut next = 0u64;
    for id in 0..disks as u64 {
        let mut d = Store::disk(ITEM, 4).unwrap().with_priority((id % 5) as i8);
        for _ in 0..10 {
            d.insert((next % kinds) as u32, 1_000);
            next += 1;
        }
        v.add_disk(id, d);
    }
    let t = mixed(rounds, kinds, |put, key, n| {
        if put {
            black_box(v.insert(ITEM, key, n));
        } else {
            black_box(v.total(ITEM, key));
            black_box(v.extract(ITEM, key, n));
        }
    });
    report("core 存取", disks, t);
    let mut full = Vault::new();
    let limits = Limits { kinds: 1, total: 1 };
    for id in 0..disks as u64 {
        let mut d = Store::new(ITEM, limits);
        d.insert(1, 1);
        full.add_disk(id, d);
    }
    let t = mixed(rounds, 1, |_, _, n| {
        black_box(full.insert(ITEM, 1, n));
    });
    report("core 满仓存入", disks, t);
}

struct Nets {
    net: Network,
    world: World,
    blocks: Registry,
}

impl Nets {
    fn put(&mut self, at: BlockPos, name: &str) {
        let new = self.blocks.lookup(name).unwrap_or(AIR);
        self.net.apply(
            &self.world,
            &[WorldEvent::BlockChanged {
                pos: at,
                old: AIR,
                new,
            }],
        );
    }
}

/// 把各分支用一根总线接成一张网，总线上下挂外部接口，让设备数到几千。
fn join(s: &mut Nets, branches: usize) {
    for z in 0..=(branches as i32 - 1) * 64 {
        let c = BlockPos::new(-1, 0, z);
        s.put(c, "base:vault_line_light");
        for dy in [-1, 1] {
            s.put(c.offset([0, dy, 0]), "base:vault_port_ext");
        }
        // 每 4 格一块控制核，容量管够这些接口。
        if z % 4 == 0 {
            for x in [-2, -3, -4, -5] {
                s.put(BlockPos::new(x, 0, z), "base:vault_hub_core");
            }
        }
    }
}

/// 若干张互不相连的满配网络。盘架贴在干线上下两侧，每条干线挂 16 台。
fn nets(disks: usize) -> (Nets, Vec<BlockPos>) {
    let mut blocks = Registry::new();
    mw_vault::register_vault_blocks(&mut blocks).unwrap();
    let mut s = Nets {
        net: Network::new(&blocks),
        world: World::new(),
        blocks,
    };
    let (mut left, mut key, mut terms) = (disks, 0u32, Vec::new());
    let mut z = 0;
    while left > 0 {
        // 四块控制核排成一列，每块向 ±z 各出一条干线，共 8 条，每条最多 16 台。
        let mut racks = Vec::new();
        for core in 0..4 {
            s.put(BlockPos::new(core, 0, z), "base:vault_hub_core");
        }
        for core in 0..4 {
            for dir in [-1, 1] {
                for step in 1..=8 {
                    let c = BlockPos::new(core, 0, z + dir * step);
                    s.put(c, "base:vault_line_trunk");
                    racks.push(c.offset([0, 1, 0]));
                    racks.push(c.offset([0, -1, 0]));
                }
            }
        }
        let term = racks.pop().unwrap();
        s.put(term, "base:vault_term");
        terms.push(term);
        for at in racks.into_iter().take(RACKS_PER_NET) {
            if left == 0 {
                break;
            }
            s.put(at, "base:vault_rack");
            for slot in 0..8.min(left) {
                let mut d = disk_for("vault_disk_4").unwrap();
                for _ in 0..KINDS {
                    d.insert(key % 100_000, 1_000);
                    key += 1;
                }
                s.net.racks().insert(at, slot, d).unwrap();
                left -= 1;
            }
        }
        z += 64;
    }
    (s, terms)
}

fn net(disks: usize, rounds: usize, single: bool) {
    let (mut s, terms) = nets(disks);
    if single {
        join(&mut s, terms.len());
    }
    let t = Instant::now();
    s.net.put(terms[0], ITEM, 1, 1);
    println!("首次建网建索引 {:.1}ms", t.elapsed().as_secs_f64() * 1e3);
    let online = s
        .net
        .site()
        .verdicts()
        .values()
        .filter(|v| v.online())
        .count();
    println!("分支 {} 个，在线设备 {online} 台", terms.len());
    let kinds = (disks as u64 * KINDS as u64).min(100_000);
    let mut i = 0;
    let t = mixed(rounds, kinds, |put, key, n| {
        let term = terms[i % terms.len()];
        i += 1;
        if put {
            black_box(s.net.put(term, ITEM, key, n));
        } else {
            black_box(s.net.take(term, ITEM, key, n, 64));
        }
    });
    report("net 存取", disks, t);
    let view = Terminal::default();
    let t = (0..rounds.min(50))
        .map(|i| {
            let t = Instant::now();
            black_box(
                s.net
                    .entries(terms[i % terms.len()], &view, &|_, k| k.to_string()),
            );
            t.elapsed()
        })
        .collect();
    report("net 列表", disks, t);
    // 每次改动布局后立即存取，量缓存失效的最坏路径。
    toggle(
        &mut s,
        terms[0],
        [0, 1, 0],
        "base:vault_line_trunk",
        "net 断开重连后存取",
        (disks, rounds),
    );
    toggle(
        &mut s,
        terms[0],
        [0, -1, 0],
        "base:vault_line_trunk",
        "net 改线后存取",
        (disks, rounds),
    );
    toggle(
        &mut s,
        terms[0],
        [0, 2, 0],
        "base:vault_rack",
        "net 增减盘架后存取",
        (disks, rounds),
    );
}

/// 在终端旁的一格反复放下、拆掉方块，每次随后存入一件。
fn toggle(
    s: &mut Nets,
    term: BlockPos,
    by: [i32; 3],
    block: &str,
    name: &str,
    (disks, rounds): (usize, usize),
) {
    let t = (0..rounds.min(50))
        .map(|i| {
            let t = Instant::now();
            s.put(term.offset(by), if i % 2 == 0 { "base:air" } else { block });
            black_box(s.net.put(term, ITEM, 1, 1));
            t.elapsed()
        })
        .collect();
    report(name, disks, t);
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: usize| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (scale, rounds) = (num(1, 1_000), num(2, 1_000));
    match a.first().map(String::as_str) {
        Some("core") => core(scale, rounds),
        Some("net") => net(scale, rounds, false),
        Some("big") => net(scale, rounds, true),
        Some("jobs") => crafting::jobs(scale),
        Some("soak") => crafting::soak(scale),
        _ => eprintln!("用法：vault_scale <core|net|big|jobs|soak> <规模> [次数]"),
    }
}
