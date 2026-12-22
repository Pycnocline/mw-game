//! 单机控制器接基础熔炉：矿进原料格，煤进燃料格，锭从成品格取回箱子。
#![cfg(feature = "factory")]

use mw_play::{default_items, ChestStack, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn run(game: &mut VoxelGame, frames: usize, seconds: f32) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), seconds);
    }
}

#[test]
fn a_controller_runs_a_furnace_line() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    for _ in 0..300 {
        run(&mut g, 1, 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let p = g.player().body.pos;
    let [x, y, z] = [p.x, p.y, p.z].map(|v| v.floor() as i32);
    let at = BlockPos::new(x + 3, y + 3, z);
    let chest = BlockPos::new(at.x, at.y, at.z + 1);
    let furnace = BlockPos::new(at.x + 1, at.y, at.z);
    let output = BlockPos::new(at.x - 1, at.y, at.z);
    for (name, pos) in [
        ("base:chest", chest),
        ("base:furnace", furnace),
        ("base:chest", output),
        ("base:controller", at),
    ] {
        let id = g.registry().lookup(name).expect(name);
        g.set_block(pos, id);
    }
    run(&mut g, 5, 0.05);
    let items = default_items().unwrap().0;
    let [ore, coal, ingot] = ["iron_ore", "coal", "iron_ingot"].map(|k| items.id(k).unwrap());
    {
        let store = g.chest_at(chest).expect("原料箱");
        let mut c = store.write().unwrap();
        assert_eq!(c.give(ChestStack::new(ore, 3)), 3);
        assert_eq!(c.give(ChestStack::new(coal, 2)), 2);
    }
    let program = "ctl:program:every(1, function()\n  move(\"src\", \"furnace\")\n  move(\"furnace\", \"out\")\nend)\n";
    g.configure_pipe(at, program).unwrap();
    for (label, pos) in [("src", chest), ("furnace", furnace), ("out", output)] {
        let spec = format!("ctl:name:{},{},{}:{label}", pos.x, pos.y, pos.z);
        g.configure_pipe(at, &spec).unwrap();
    }
    run(&mut g, 600, 0.1);
    let out = g.chest_at(output).expect("成品箱");
    assert_eq!(out.read().unwrap().count_of(ingot.0), 3, "三块矿烧出三个锭");
    let source = g.chest_at(chest).expect("原料箱");
    assert_eq!(source.read().unwrap().count_of(ore.0), 0);
}
