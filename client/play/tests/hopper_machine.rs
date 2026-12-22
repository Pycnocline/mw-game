#![cfg(feature = "factory")]
//! 铁器时代的单点自动：箱子、漏斗、粉碎机、漏斗、箱子竖着叠，旁边一座风机直接带动，不用管道和电缆。

use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

fn step_ms(g: &mut VoxelGame, mut left: u64, frame: u64) {
    while left > 0 {
        let step = left.min(frame);
        g.frame(&FrameInput::default(), step as f32 / 1000.0);
        left -= step;
    }
}

struct Tower {
    input: BlockPos,
    feed: BlockPos,
    drain: BlockPos,
    output: BlockPos,
}

fn build(g: &mut VoxelGame, power: bool) -> Tower {
    let p = g.player().body.pos.floor().as_ivec3();
    let at = |dy| BlockPos::new(p.x + 2, p.y + dy, p.z);
    let parts = [
        (at(3), "base:chest"),
        (at(4), "base:hopper_floor"),
        (at(5), "base:crusher"),
        (at(6), "base:hopper_floor"),
        (at(7), "base:chest"),
    ];
    let hub = BlockPos::new(p.x + 3, p.y + 5, p.z);
    for (pos, name) in parts
        .into_iter()
        .chain(power.then_some((hub, "base:wind_hub")))
    {
        let id = g.registry().lookup(name).unwrap();
        g.set_block(pos, id).unwrap();
    }
    step_ms(g, 16, 16);
    let ore = g.items().id("iron_ore").unwrap();
    let chest = g.chest_at(at(7)).unwrap();
    let mut chest = chest.write().unwrap();
    chest.set_slot(0, Some(ItemStack::new(ore, 8)));
    Tower {
        input: at(7),
        feed: at(6),
        drain: at(4),
        output: at(3),
    }
}

fn held(g: &mut VoxelGame, at: BlockPos, item: &str) -> u32 {
    let id = g.items().id(item).unwrap().0;
    let chest = g.chest_at(at).unwrap();
    let n = chest.read().unwrap().count_of(id);
    n
}

#[test]
fn hoppers_feed_and_empty_a_driven_crusher() {
    for frame in [16, 100] {
        let mut g = game();
        let t = build(&mut g, true);
        assert!(!g.line_running(), "还没出货");
        step_ms(&mut g, 20_000, frame);
        assert!(g.line_running(), "漏斗在接成品，算产线动起来了");
        step_ms(&mut g, 100_000, frame);
        assert_eq!(held(&mut g, t.input, "iron_ore"), 0);
        assert_eq!(held(&mut g, t.feed, "iron_ore"), 0);
        assert_eq!(held(&mut g, t.drain, "iron_dust"), 0);
        assert_eq!(held(&mut g, t.output, "iron_dust"), 12, "8 矿出 12 粉");
        step_ms(&mut g, 12_000, frame);
        assert!(!g.line_running(), "料用完就停了");
    }
}

#[test]
fn an_undriven_crusher_takes_ore_but_makes_nothing() {
    let mut g = game();
    let t = build(&mut g, false);
    step_ms(&mut g, 20_000, 100);
    assert_eq!(held(&mut g, t.input, "iron_ore"), 0, "矿进了机器");
    assert_eq!(held(&mut g, t.output, "iron_dust"), 0);
    assert!(!g.line_running());
}
