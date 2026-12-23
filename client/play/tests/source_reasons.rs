//! 发电设备停着时，准星信息写明原因：风机头顶被挡和水轮旁边没有水各不相同。

#![cfg(feature = "factory")]

mod arena_kit;

use mw_play::{default_items, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn frames(g: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        g.frame(&FrameInput::default(), 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_stopped_power_source_says_why() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 303, cfg).unwrap();
    frames(&mut g, 180);
    arena_kit::flatten(&mut g);
    let (items, _) = default_items().unwrap();
    let feet = g.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(feet.x + 3, feet.y, feet.z);
    let lid = at.offset([0, 5, 0]);
    let [hub, wheel, stone] = ["base:wind_hub", "base:waterwheel_t0", "base:stone"]
        .map(|n| g.registry().lookup(n).unwrap());
    g.set_block(lid, stone).unwrap();
    g.set_block(at, hub).unwrap();
    frames(&mut g, 40);
    let covered = g.machine_status(at, &items).unwrap();
    assert!(covered.contains("头顶"), "{covered}");
    g.set_block(at, AIR);
    g.set_block(at, wheel).unwrap();
    frames(&mut g, 40);
    let dry = g.machine_status(at, &items).unwrap();
    assert!(dry.contains("流动的水"), "{dry}");
}

#[test]
fn a_machine_whose_fan_turns_another_one_says_so() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 303, cfg).unwrap();
    frames(&mut g, 180);
    arena_kit::flatten(&mut g);
    let (items, _) = default_items().unwrap();
    let feet = g.player().body.pos.floor().as_ivec3();
    let hub = BlockPos::new(feet.x + 3, feet.y, feet.z);
    let sides = [hub.offset([1, 0, 0]), hub.offset([-1, 0, 0])];
    let [fan, crusher] = ["base:wind_hub", "base:crusher"].map(|n| g.registry().lookup(n).unwrap());
    g.set_block(hub, fan).unwrap();
    for at in sides {
        g.set_block(at, crusher).unwrap();
    }
    frames(&mut g, 40);
    let lump = items.id("iron_ore").unwrap().0;
    for at in sides {
        let ind = g.industry().unwrap();
        ind.with_machine(at, |unit| unit.input.insert(lump, 32))
            .unwrap();
    }
    frames(&mut g, 40);
    let told = sides.map(|at| g.machine_status(at, &items).unwrap());
    let starved = told.iter().filter(|t| t.contains("一架带一台")).count();
    assert_eq!(starved, 1, "{told:?}");
}

/// 风机和水轮按朝向摆出来是四种状态，哪一种都要带得动挨着的机器。
#[test]
fn a_fan_placed_facing_any_way_drives_its_neighbour() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 303, cfg).unwrap();
    frames(&mut g, 180);
    arena_kit::flatten(&mut g);
    let (items, _) = default_items().unwrap();
    let feet = g.player().body.pos.floor().as_ivec3();
    let crusher = g.registry().lookup("base:crusher:west").unwrap();
    let fans = ["", ":east", ":south", ":west"].map(|way| format!("base:wind_hub{way}"));
    let lump = items.id("iron_ore").unwrap().0;
    let spots = [-6, -2, 2, 6].map(|z| BlockPos::new(feet.x + 3, feet.y, feet.z + z));
    for (at, fan) in spots.into_iter().zip(&fans) {
        let fan = g.registry().lookup(fan).unwrap();
        g.set_block(at, crusher).unwrap();
        g.set_block(at.offset([1, 0, 0]), fan).unwrap();
    }
    frames(&mut g, 40);
    for at in spots {
        let ind = g.industry().unwrap();
        ind.with_machine(at, |unit| unit.input.insert(lump, 32))
            .unwrap();
    }
    frames(&mut g, 40);
    for (at, fan) in spots.into_iter().zip(&fans) {
        let told = g.machine_status(at, &items).unwrap();
        assert!(told.contains("运行中"), "{fan}: {told}");
    }
}
