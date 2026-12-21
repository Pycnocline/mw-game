//! 静止基地的每帧扫描耗时：大量空闲熔炉或装着盘的盘架时，熔炉段与盘架段各花多久。
//! cargo run --release --locked -p mw-play --example idle_scan -- furnaces 10000
//! cargo run --release --locked -p mw-play --example idle_scan -- racks 10000
//! `burning` 让全部熔炉都在烧，核对没有休眠可用时不变慢。
#![deny(missing_docs, unsafe_code)]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR, CHUNK_SIZE};
use std::time::Duration;

const FRAMES: usize = 400;
const DT: f32 = 1.0 / 60.0;

/// 已载入区块里离玩家最高的 `n` 个空格，按坐标定序。
fn cells(game: &VoxelGame, n: usize) -> Vec<BlockPos> {
    let mut chunks = game.loaded_chunks();
    chunks.sort_by_key(|c| (-c.y, c.x, c.z));
    let per = 0..(CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE);
    let out: Vec<_> = chunks
        .iter()
        .flat_map(|c| {
            per.clone()
                .map(move |k| c.origin().offset([k & 15, k >> 8, (k >> 4) & 15]))
        })
        .filter(|p| game.block(*p) == Some(AIR))
        .take(n)
        .collect();
    assert_eq!(out.len(), n, "载入的空格不够");
    out
}

fn quantile(sorted: &[Duration], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e6
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map_or("furnaces", String::as_str);
    let n: usize = args.get(1).map_or(10_000, |s| s.parse().unwrap());
    let cfg = StreamConfig {
        radius_h: 4,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..600 {
        game.frame(&FrameInput::default(), DT);
        std::thread::sleep(Duration::from_millis(2));
    }
    let (items, _) = game.shared_catalog();
    let mut inv = PlayerInv::new();
    let part = match what {
        "furnaces" | "burning" => {
            let block = game.registry().lookup("base:furnace").unwrap();
            for p in cells(&game, n) {
                game.set_block(p, block).unwrap();
                let f = game.furnace_at(p).unwrap();
                let mut f = f.write().unwrap();
                let stack = |key: &str, n| Some(ItemStack::new(items.id(key).unwrap(), n));
                f.output = stack("iron_ingot", 3);
                if what == "burning" {
                    f.fuel = stack("coal", 64);
                    f.inputs[0] = stack("iron_ore", 64);
                }
            }
            "furnaces"
        }
        "racks" => {
            let block = game.registry().lookup("base:vault_rack").unwrap();
            let disk = mw_play::disk_for("vault_disk_1").unwrap();
            for p in cells(&game, n) {
                game.set_block(p, block).unwrap();
                let racks = game.vault().unwrap().racks();
                racks.insert(p, 0, disk.clone()).unwrap();
            }
            "disks"
        }
        _ => panic!("场景只有 furnaces、burning、racks"),
    };
    let mut times = Vec::with_capacity(FRAMES);
    for i in 0..FRAMES + 60 {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&FrameInput::default(), DT, &mut s);
        if i >= 60 {
            times.push(
                game.step_times()
                    .iter()
                    .filter(|p| p.0 == part)
                    .map(|p| p.1)
                    .sum(),
            );
        }
    }
    times.sort();
    println!(
        "{what} n={n} 段={part} 每帧微秒 P50={:.1} P99={:.1} 最大={:.1}",
        quantile(&times, 0.5),
        quantile(&times, 0.99),
        quantile(&times, 1.0)
    );
}
