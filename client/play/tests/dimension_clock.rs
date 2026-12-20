//! #937 第 5 步：停放维度按唯一的全局游戏时钟推进。
//! 两个维度各有一台带电的破碎机；不论帧率、切维次数与切维时刻，同一游戏时刻的工业状态相同。
#![cfg(feature = "factory")]

use mw_machine::{Machine, MachineState};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

const SECONDS: u64 = 8;

fn deep() -> DimensionId {
    DimensionId::parse("pack:deep").unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    crusher: MachineState,
    now_ms: u64,
    fuel: u64,
    stored: u64,
    machines: usize,
}

fn settle(game: &mut VoxelGame, p: BlockPos) {
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.0);
        if game.block(p).is_some() && game.stream_is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入：{p:?}");
}

/// 在当前活动维度里摆发电机、电缆、破碎机并加料，返回破碎机位置。
fn build(game: &mut VoxelGame) -> BlockPos {
    let f = game.player().body.pos.floor().as_ivec3();
    let start = BlockPos::new(f.x + 1, f.y + 2, f.z + 1);
    settle(game, start);
    for (dx, name) in [
        (0, "base:generator"),
        (1, "base:cable"),
        (2, "base:cable"),
        (3, "base:crusher"),
    ] {
        let block = game.registry().lookup(name).unwrap();
        game.set_block(start.offset([dx, 0, 0]), block).unwrap();
    }
    game.frame(&Default::default(), 0.0);
    let host = game.industry().unwrap();
    assert_eq!(host.add_fuel(start, "coal", 1), 1);
    let ore = host.items().id("copper_ore").unwrap().0;
    let crusher = start.offset([3, 0, 0]);
    assert_eq!(
        host.with_machine(crusher, |m| m.input.insert(ore, 6)),
        Some(6)
    );
    crusher
}

fn snapshot(game: &mut VoxelGame, crusher: BlockPos) -> Snapshot {
    let production = game.production_snapshot();
    let host = game.industry().unwrap();
    Snapshot {
        crusher: host.read_machine(crusher, Machine::capture).unwrap(),
        now_ms: host.now_ms(),
        fuel: production.fuel,
        stored: production.stored,
        machines: production.machines,
    }
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

/// 一局两个维度，同坐标各摆一台带电破碎机，回到主维度，时间还没走。
fn two_dimension_game() -> (VoxelGame, BlockPos) {
    two_dimension_game_in(VoxelGame::new(937, cfg()).unwrap())
}

fn two_dimension_game_in(mut game: VoxelGame) -> (VoxelGame, BlockPos) {
    game.allow_flight(true);
    assert!(game.set_flying(true));
    let main_machine = build(&mut game);
    let def = DimensionDef {
        id: deep(),
        pin: GeneratorPin::default(),
        spawn: None,
    };
    game.create_dimension(def).unwrap();
    game.switch_dimension(&deep()).unwrap();
    let deep_machine = build(&mut game);
    assert_eq!(main_machine, deep_machine, "同坐标");
    game.switch_dimension(&DimensionId::main()).unwrap();
    (game, main_machine)
}

type Step = (&'static str, u32, f32);

/// 按计划推进：`"main"` 或 `"deep"` 表示这一段帧所在的活动维度。
/// 返回两个维度在同一游戏时刻的状态（先主后深）。
fn play(plan: &[Step]) -> [Snapshot; 2] {
    let (mut game, machine) = two_dimension_game();
    for &(dim, frames, dt) in plan {
        let id = if dim == "main" {
            DimensionId::main()
        } else {
            deep()
        };
        game.switch_dimension(&id).unwrap();
        for _ in 0..frames {
            game.frame(&Default::default(), dt);
            // 活动维度推到哪，停放维度就追到哪（预算内），不会越过全局时钟。
            let lag = game.dimension_lag_ms(&if dim == "main" {
                deep()
            } else {
                DimensionId::main()
            });
            assert_eq!(lag, 0, "停放维度落后了 {lag} 毫秒");
        }
    }
    assert_eq!(game.global_time_ms(), SECONDS * 1000);
    game.switch_dimension(&DimensionId::main()).unwrap();
    let main = snapshot(&mut game, machine);
    game.switch_dimension(&deep()).unwrap();
    let deep = snapshot(&mut game, machine);
    [main, deep]
}

#[test]
fn parked_dimensions_follow_the_global_clock_at_any_frame_rate_and_switch_schedule() {
    // 基准：整段都在主维度，深维度一直停放，一帧 0.25 秒。
    let reference = play(&[("main", 32, 0.25)]);
    assert!(
        reference[1].crusher.output.iter().any(|s| s.count > 0),
        "停放的维度也在生产：{:?}",
        reference[1]
    );
    assert_eq!(
        reference[0], reference[1],
        "同样的布置、同样的时间，两个维度结果一样"
    );

    // 整段都在深维度；主维度停放。
    assert_eq!(play(&[("deep", 64, 0.125)]), reference);
    // 来回切，帧长不同，奇数个 62.5 毫秒帧让切维发生在毫秒中间。
    let mixed = [
        ("main", 9, 0.0625),
        ("deep", 7, 0.0625),
        ("main", 4, 0.5),
        ("deep", 20, 0.125),
        ("main", 10, 0.25),
    ];
    assert_eq!(play(&mixed), reference);
    // 逐帧切换。
    let flip: Vec<Step> = (0..64)
        .map(|i| (if i % 2 == 0 { "main" } else { "deep" }, 1, 0.125))
        .collect();
    assert_eq!(play(&flip), reference);
}

#[test]
fn a_huge_step_carries_the_unfinished_catch_up_to_later_frames_without_losing_time() {
    let (mut game, machine) = two_dimension_game();
    // 一帧 8 秒不超预算，一次追平；再给一个远超预算的长帧，滞后量跨帧结转，时间一点不丢。
    game.frame(&Default::default(), 8.0);
    assert_eq!(game.dimension_lag_ms(&deep()), 0);
    let before = game.global_time_ms();
    assert_eq!(before, SECONDS * 1000);
    game.frame(&Default::default(), 600.0);
    let lag = game.dimension_lag_ms(&deep());
    assert!(lag > 0, "单帧预算有限，应留有滞后量");
    assert_eq!(game.global_time_ms(), before + 600_000);
    let mut frames = 0;
    while game.dimension_lag_ms(&deep()) > 0 {
        frames += 1;
        assert!(frames < 20, "滞后量应逐帧消化");
        game.frame(&Default::default(), 0.0);
    }
    assert_eq!(game.global_time_ms(), before + 600_000);
    // 追平后与一次性推进同一段时间的结果一致：另起一局，直接一帧推 608 秒。
    let (mut direct, _) = two_dimension_game();
    direct.frame(&Default::default(), 608.0);
    direct.switch_dimension(&deep()).unwrap();
    game.switch_dimension(&deep()).unwrap();
    assert_eq!(snapshot(&mut game, machine), snapshot(&mut direct, machine));
}

#[test]
fn reload_restores_each_dimensions_industry_at_the_same_game_time() {
    let dir = std::env::temp_dir().join(format!("mw-dim-clock-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut game, machine) =
        two_dimension_game_in(VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap());
    // 深维度整段停放，主维度推进 4 秒；两个维度都走到同一时刻。
    for _ in 0..32 {
        game.frame(&Default::default(), 0.125);
    }
    game.switch_dimension(&deep()).unwrap();
    let saved_deep = snapshot(&mut game, machine);
    game.switch_dimension(&DimensionId::main()).unwrap();
    let saved_main = snapshot(&mut game, machine);
    assert_eq!(saved_main.now_ms, 4000);
    assert_eq!(saved_deep, saved_main);
    game.save().unwrap();
    drop(game);

    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    assert_eq!(game.dimension_ids().len(), 2);
    assert_eq!(game.global_time_ms(), 4000);
    assert_eq!(game.dimension_lag_ms(&deep()), 0);
    assert_eq!(snapshot(&mut game, machine), saved_main);
    game.switch_dimension(&deep()).unwrap();
    assert_eq!(snapshot(&mut game, machine), saved_deep);
    // 存读之后继续走，两个维度继续同步。
    for _ in 0..32 {
        game.frame(&Default::default(), 0.125);
    }
    assert_eq!(game.dimension_lag_ms(&DimensionId::main()), 0);
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}
