//! 信号电路开关机器：一个维度有玩家在，另一个停放着，两边同一时刻的机器完全相同；帧长不影响结果。
#![cfg(feature = "factory")]

use mw_factory_host::{cover_item, CoverWant};
use mw_machine::{Machine, MachineState};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

const TOP: u8 = 2;

fn deep() -> DimensionId {
    DimensionId::parse("pack:deep").unwrap()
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

/// 自振电路约 0.9 秒一个来回，经线接到粉碎机顶上的开关件。返回粉碎机的位置。
fn build(game: &mut VoxelGame) -> BlockPos {
    let f = game.player().body.pos.floor().as_ivec3();
    let start = BlockPos::new(f.x + 1, f.y + 2, f.z + 1);
    settle(game, start);
    let crusher = start.offset([2, 0, 0]);
    for (at, name) in [
        ([0, 0, 0], "generator"),
        ([1, 0, 0], "cable"),
        ([2, 0, 0], "crusher"),
        ([5, 1, 0], "signal_inverter:west"),
        ([6, 1, 0], "signal_delay_8:west"),
        ([7, 1, 0], "signal_wire"),
        ([7, 1, 1], "signal_wire"),
        ([6, 1, 1], "signal_wire"),
        ([5, 1, 1], "signal_wire"),
        ([4, 1, 1], "signal_wire"),
        ([4, 1, 0], "signal_wire"),
        ([3, 1, 0], "signal_wire"),
        ([2, 1, 0], "signal_wire"),
    ] {
        let id = game.registry().lookup(&format!("base:{name}")).unwrap();
        game.set_block(start.offset(at), id).unwrap();
    }
    game.frame(&Default::default(), 0.0);
    let host = game.industry().unwrap();
    assert_eq!(host.add_fuel(start, "coal", 4), 4);
    let ore = host.items().id("copper_ore").unwrap().0;
    host.with_machine(crusher, |m| m.input.insert(ore, 60));
    let spec = cover_item(TOP, Some(&CoverWant::Switch(1)));
    host.configure(crusher, &spec).unwrap();
    game.frame(&Default::default(), 0.0);
    crusher
}

/// 按每帧 `ms` 毫秒走 12 秒，返回（有玩家的维度，停放的维度）里粉碎机的状态。
fn play(ms: u64) -> [MachineState; 2] {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(937, cfg).unwrap();
    game.allow_flight(true);
    assert!(game.set_flying(true));
    let here = build(&mut game);
    let def = DimensionDef {
        id: deep(),
        pin: GeneratorPin::default(),
        spawn: None,
    };
    game.create_dimension(def).unwrap();
    game.switch_dimension(&deep()).unwrap();
    let there = build(&mut game);
    game.switch_dimension(&DimensionId::main()).unwrap();
    for _ in 0..12_000 / ms {
        game.frame(&Default::default(), ms as f32 / 1000.0);
    }
    let read = |game: &mut VoxelGame, at| {
        let host = game.industry().unwrap();
        host.read_machine(at, Machine::capture).unwrap()
    };
    let active = read(&mut game, here);
    game.switch_dimension(&deep()).unwrap();
    [active, read(&mut game, there)]
}

#[test]
fn a_clock_switches_machines_the_same_with_or_without_a_player() {
    let [active, parked] = play(20);
    // 一批 4 秒出 3 粉。一直开着的话 12 秒差不多做完三批，时开时关只够一批。
    assert_eq!(active.output[0].count, 3, "{active:?}");
    assert_eq!(active, parked);
    assert_eq!(play(100), [active, parked]);
}
