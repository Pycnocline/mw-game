//! 整局游戏里的信号电路压力：`cargo run --release -p mw-play --example circuit_load`。
//!
//! 在已载入的区块里铺满自振电路（反相元件绕回自己，旁边一盏灯），比较铺之前、运行中、
//! 再加上每秒成片开关灯时的每帧耗时。含世界写入、光照和区块网格，不含显卡。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::Instant;

fn frames(game: &mut VoxelGame, label: &str, n: usize) {
    let mut ms: Vec<f64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            game.frame(&FrameInput::default(), 1.0 / 60.0);
            let spent = t.elapsed();
            // 按 60 帧的节奏给后台线程留时间，与真实游玩一致。
            std::thread::sleep(std::time::Duration::from_millis(16).saturating_sub(spent));
            spent.as_secs_f64() * 1e3
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "{label}：每帧中位 {:.2} ms，p99 {:.2} ms，最长 {:.2} ms",
        ms[n / 2],
        ms[n * 99 / 100],
        ms[n - 1]
    );
}

fn main() {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Default::default(), None, 2026, cfg).expect("开局");
    for _ in 0..400 {
        game.frame(&FrameInput::default(), 1.0 / 60.0);
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    frames(&mut game, "空世界", 300);

    let id = |game: &VoxelGame, n: &str| game.registry().lookup(&format!("base:{n}")).unwrap();
    let (not, wire, lamp) = (
        id(&game, "signal_inverter"),
        id(&game, "signal_wire"),
        id(&game, "signal_lamp"),
    );
    let feet = game.player().body.pos.floor().as_ivec3();
    let mut units = 0;
    // 从玩家头顶往上铺，免得改动地形。
    for y in (4..36).step_by(2) {
        for x in (-64..64).step_by(4) {
            for z in (-64..64).step_by(4) {
                let at = |dx, dz| BlockPos::new(feet.x + x + dx, feet.y + y, feet.z + z + dz);
                if game.block(at(0, 0)) != Some(AIR) || game.block(at(2, 0)) != Some(AIR) {
                    continue;
                }
                game.set_block(at(0, 0), not);
                for (dx, dz) in [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1)] {
                    game.set_block(at(dx, dz), wire);
                }
                game.set_block(at(2, 0), lamp);
                units += 1;
            }
        }
    }
    println!("铺了 {units} 组自振电路，共 {} 个元件和灯", units * 2);
    frames(&mut game, "刚铺好的一秒", 60);
    frames(&mut game, "随后五秒", 300);
    frames(&mut game, "稳定后五秒", 300);
}
