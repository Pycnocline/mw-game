//! #937 跨三个区块布线，走远后全部卸载，与原地生产对比，再返回并读档。
#![cfg(feature = "factory")]
use mw_machine::{Machine, MachineState};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, CHUNK_SIZE};

fn until(game: &mut VoxelGame, ready: impl Fn(&VoxelGame) -> bool) {
    for _ in 0..2500 {
        game.frame(&Default::default(), 0.0);
        if !game.teleporting() && ready(game) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块未到达预期的驻留状态");
}

fn run(leave: bool, n: usize, threads: usize) -> MachineState {
    let path = std::env::temp_dir().join(format!(
        "mw-grid-residency-{}-{leave}-{n}-{threads}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    let cfg = || StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads,
        ..Default::default()
    };
    let mut game = VoxelGame::open(Some(path.clone()), 937, cfg()).unwrap();
    until(&mut game, |g| g.stream_is_idle());
    let home = game.player().body.pos;
    let feet = BlockPos::new(
        home.x.floor() as i32,
        home.y.floor() as i32,
        home.z.floor() as i32,
    );
    let start = BlockPos::new(feet.chunk().origin().x - 1, feet.y + 2, feet.z + 1);
    let at = |dx| start.offset([dx, 0, 0]);
    let end = CHUNK_SIZE + 1;
    for dx in 0..=end {
        let name = if dx == 0 {
            "base:generator"
        } else if dx == end {
            "base:crusher"
        } else {
            "base:cable"
        };
        let b = game.registry().lookup(name).unwrap();
        game.set_block(at(dx), b).unwrap();
    }
    game.frame(&Default::default(), 0.);
    let host = game.industry().unwrap();
    assert_eq!(host.add_fuel(at(0), "coal", 1), 1);
    let copper = host.items().id("copper_ore").unwrap().0;
    host.with_machine(at(end), |m| m.input.insert(copper, 6))
        .unwrap();
    // 装好三批原料，先在原地接单。纯卸载不能让正在加工的批次断电。
    game.frame(&Default::default(), 0.0);
    if leave {
        game.teleport(home + glam::DVec3::X * 512.);
        until(&mut game, |g| (0..=end).all(|dx| g.block(at(dx)).is_none()));
    }
    for _ in 0..n {
        game.frame(&Default::default(), 14.0 / n as f32);
    }
    let state = |g: &mut VoxelGame| {
        g.industry()
            .unwrap()
            .read_machine(at(end), Machine::capture)
            .unwrap()
    };
    let actual = state(&mut game);
    assert_eq!(game.base_snapshot().now_ms, 14_000);
    assert_eq!(game.actor_sim_ms(), 14_000);
    assert_eq!(game.industry().unwrap().now_ms(), 14_000);
    if leave {
        game.teleport(home);
        until(&mut game, |g| (0..=end).all(|dx| g.block(at(dx)).is_some()));
        assert_eq!(actual, state(&mut game));
    }
    game.save().unwrap();
    drop(game);
    let mut restored = VoxelGame::open(Some(path.clone()), 937, cfg()).unwrap();
    until(&mut restored, |g| {
        (0..=end).all(|dx| g.block(at(dx)).is_some())
    });
    assert_eq!(restored.base_snapshot().now_ms, 14_000);
    assert_eq!(actual, state(&mut restored));
    drop(restored);
    std::fs::remove_dir_all(path).unwrap();
    actual
}

#[test]
fn power_and_work_survive_eviction_return_and_save() {
    let reference = run(false, 112, 1);
    // 每批 2 矿产 3 粉，4 秒 × 20 单位/秒。三批共用 12 秒，末尾 2 秒空闲。
    assert_eq!(reference.next_seq, 3);
    assert_eq!(reference.output.iter().map(|s| s.count).sum::<u32>(), 9);
    assert_eq!(reference.energy_used, 240_000);
    assert_eq!(run(true, 1, 2), reference);
    assert_eq!(run(true, 112, 4), reference);
}
