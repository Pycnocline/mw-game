//! 分区增量历史的持续发布基准：4096 个区块各一个实体，每批每区块移动一次。
//! 每区块 256 帧；全服预算压到 48 MiB，使稳定后每批都要淘汰约 4096 帧，
//! 打印预算触顶前后每批发布耗时的中位数。
//! 用法：`cargo run --release --example partition_history`

use mw_network::sync::{PartHistory, PartHistoryConfig, PartOp};
use mw_wire::WireActorDelta;
use mw_world::ChunkPos;
use std::time::Instant;

const CHUNKS: i32 = 4096;
const BATCHES: usize = 300;

fn chunk(n: i32) -> ChunkPos {
    ChunkPos {
        x: n % 64,
        y: 0,
        z: n / 64,
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let mut h = PartHistory::new(PartHistoryConfig {
        total_bytes: 48 << 20,
        ..PartHistoryConfig::default()
    });
    let spawns: Vec<PartOp> = (0..CHUNKS)
        .map(|n| PartOp::Spawn {
            chunk: chunk(n),
            delta: WireActorDelta::Spawned {
                id: n as u64 + 1,
                kind_slot: 0,
                pos_mm: [0; 3],
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            },
        })
        .collect();
    h.publish(&spawns);
    let mut times = Vec::new();
    let mut first_eviction = None;
    for b in 0..BATCHES {
        let ops: Vec<PartOp> = (0..CHUNKS)
            .map(|n| PartOp::Move {
                chunk: chunk(n),
                res: 1,
                delta: WireActorDelta::Moved {
                    id: n as u64 + 1,
                    pos_mm: [b as i32, 0, 0],
                    vel_mm_s: [0; 3],
                    yaw_mdeg: 0,
                },
            })
            .collect();
        let t = Instant::now();
        h.publish(&ops);
        times.push(t.elapsed().as_secs_f64() * 1e3);
        if first_eviction.is_none() && h.stats().evicted_frames > 0 {
            first_eviction = Some(b);
        }
    }
    let s = h.stats();
    let at = first_eviction.unwrap_or(BATCHES);
    let mut before: Vec<f64> = times[at.saturating_sub(15)..at.saturating_sub(5).max(1)].to_vec();
    let mut after: Vec<f64> = times[(at + 10).min(BATCHES - 10)..(at + 20).min(BATCHES)].to_vec();
    println!(
        "首次淘汰在第 {at} 批；占用 {} MiB；已淘汰 {} 帧",
        s.bytes >> 20,
        s.evicted_frames
    );
    println!(
        "每批发布中位数：触顶前 {:.2} ms，触顶后 {:.2} ms",
        median(&mut before),
        median(&mut after)
    );
}
