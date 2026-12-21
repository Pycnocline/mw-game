//! 流体与下落改由 `mw-mod-physics` 以整数游戏毫秒推进后的宿主验收：
//! 文档第 5 节的算例、帧率无关、卡顿补算收敛、维度停放期间冻结。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn frames(g: &mut VoxelGame, dts: &[f32]) {
    for &dt in dts {
        g.frame(&FrameInput::default(), dt);
    }
}

fn warm_up(g: &mut VoxelGame) {
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 1.0 / 64.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    settle(g);
}

/// 不再给时间，反复调度直到物理追上游戏时刻、队列清空。
fn settle(g: &mut VoxelGame) {
    for _ in 0..600 {
        let p = g.physics_progress();
        if p.owed_fluid_ms < 50
            && p.owed_fall_ms < 60
            && p.pending_fluid == 0
            && p.pending_fall == 0
        {
            return;
        }
        g.frame(&FrameInput::default(), 0.0);
    }
    panic!("补算没有收敛：{:?}", g.physics_progress());
}

#[test]
fn the_worked_example_of_a_600ms_stall_holds_at_host_level() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    assert_eq!(g.global_time_ms(), 0);
    // 一帧 600 ms：首轮至多推进流体 200 ms、下落与支撑 180 ms，分别还欠 400 和 420 ms。
    g.frame(&FrameInput::default(), 0.6);
    assert_eq!(g.global_time_ms(), 600);
    let p = g.physics_progress();
    assert_eq!((p.fluid_steps, p.fall_steps), (4, 3));
    assert_eq!((p.owed_fluid_ms, p.owed_fall_ms), (400, 420));
    // 没有新增时间也继续分轮追赶，最终共 12 和 10 步。
    for _ in 0..40 {
        g.frame(&FrameInput::default(), 0.0);
    }
    let p = g.physics_progress();
    assert_eq!((p.fluid_steps, p.fall_steps), (12, 10));
    assert_eq!((p.owed_fluid_ms, p.owed_fall_ms), (0, 0));
}

/// 二进制小数的帧长在毫秒与纳秒余量上都精确，各种切法总时长严格相等。
fn schedule(kind: &str, total_s: f32) -> Vec<f32> {
    let steady = |dt: f32| vec![dt; (total_s / dt) as usize];
    match kind {
        "31fps" => steady(1.0 / 32.0),
        "64fps" => steady(1.0 / 64.0),
        "128fps" => steady(1.0 / 128.0),
        "spikes" => {
            let mut out = Vec::new();
            let mut sum = 0.0_f32;
            for spike in [0.5_f32, 0.75, 0.25, 0.5] {
                for _ in 0..20 {
                    out.push(1.0 / 64.0);
                    sum += 1.0 / 64.0;
                }
                out.push(spike);
                sum += spike;
            }
            while sum < total_s {
                out.push(1.0 / 64.0);
                sum += 1.0 / 64.0;
            }
            out
        }
        _ => unreachable!(),
    }
}

const REGION: i32 = 7;

/// 脚边一处空地：（水源位置，地面格，半空沙位置）。
fn spot(g: &VoxelGame) -> (BlockPos, BlockPos, BlockPos) {
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as i32 + 2, f.z.floor() as i32);
    let ground = (0..f.y.floor() as i32 + 5)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .expect("脚下有地面");
    (
        BlockPos::new(x, ground.y + 3, z),
        ground,
        BlockPos::new(x - 3, ground.y + 5, z + 1),
    )
}

fn region(g: &VoxelGame, ground: BlockPos) -> Vec<u32> {
    let mut out = Vec::new();
    for dy in -3..=8 {
        for dx in -REGION..=REGION {
            for dz in -REGION..=REGION {
                let p = BlockPos::new(ground.x + dx, ground.y + dy, ground.z + dz);
                out.push(g.block(p).map_or(u32::MAX, |b| b.0));
            }
        }
    }
    out
}

/// 在同一起点放下水源和半空的沙，按 `kind` 的帧长走满 4 秒，再补算到收敛。
struct Run {
    cells: Vec<u32>,
    prog: mw_play::PhysicsProgress,
    spot: (BlockPos, BlockPos, BlockPos),
    game: VoxelGame,
}

fn experiment(kind: &str) -> Run {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    warm_up(&mut g);
    let at = spot(&g);
    let (src, ground, sand_at) = at;
    let water = g.registry().lookup("base:water").expect("水已登记");
    let sand = g.registry().lookup("base:sand").expect("沙已登记");
    g.set_block(src, water);
    g.set_block(sand_at, sand);
    // 沙下方的花草先拔掉：下落方块砸在花草上会碎成掉落物。
    for dy in (-7..=0).rev() {
        let below = sand_at.offset([0, dy - 1, 0]);
        let Some(b) = g.block(below).filter(|&b| b != AIR) else {
            continue;
        };
        if g.registry().def(b).is_some_and(|d| d.solid) {
            break;
        }
        g.set_block(below, AIR);
    }
    let start = g.global_time_ms();
    frames(&mut g, &schedule(kind, 4.0));
    assert_eq!(g.global_time_ms() - start, 4_000, "{kind} 总时长");
    settle(&mut g);
    Run {
        cells: region(&g, ground),
        prog: g.physics_progress(),
        spot: at,
        game: g,
    }
}

#[test]
fn fluids_and_falling_blocks_reach_the_same_world_at_any_frame_rate_and_after_lag_spikes() {
    let runs: Vec<_> = ["31fps", "64fps", "128fps", "spikes"]
        .into_iter()
        .map(|k| (k, experiment(k)))
        .collect();
    let first = &runs[0].1;
    for (name, run) in &runs[1..] {
        assert_eq!(run.cells, first.cells, "{name} 与 {} 的世界不同", runs[0].0);
        let (p, q) = (&run.prog, &first.prog);
        assert_eq!(
            (p.now_ms, p.fluid_steps, p.fall_steps),
            (q.now_ms, q.fluid_steps, q.fall_steps),
            "{name} 与 {} 的步数不同",
            runs[0].0
        );
    }
    // 不是空转：水真的流了，沙真的落了。
    let g = &first.game;
    let (src, ground, sand_at) = first.spot;
    let sand = g.registry().lookup("base:sand").unwrap();
    assert!(
        g.block(src.offset([0, -1, 0]))
            .is_some_and(|b| g.registry().fluid(b).is_some()),
        "水往下流"
    );
    assert_ne!(g.block(sand_at), Some(sand), "沙离开半空");
    // 沙所在的那一列可能比量地面的那一列低几格。
    let landed = (-3..=4)
        .map(|dy| BlockPos::new(sand_at.x, ground.y + dy, sand_at.z))
        .any(|p| g.block(p) == Some(sand));
    assert!(landed, "沙落到了地上");
}

#[test]
fn a_lag_spike_is_caught_up_over_later_frames_without_dropping_time() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    warm_up(&mut g);
    let before = g.physics_progress();
    g.frame(&FrameInput::default(), 2.0);
    let after = g.physics_progress();
    // 旧实现把单帧欠时丢到只剩一个步长；现在一帧至多 4 和 3 步，其余留作欠时。
    assert!(after.fluid_steps - before.fluid_steps <= 4);
    assert!(after.fall_steps - before.fall_steps <= 3);
    assert!(after.owed_fluid_ms >= 1_000, "{after:?}");
    settle(&mut g);
    let end = g.physics_progress();
    assert_eq!(end.fluid_steps, end.now_ms / 50);
    assert_eq!(end.fall_steps, end.now_ms / 60);
}
