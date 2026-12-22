//! 单机自动合成器：拉杆每接通一次做一份，漏斗补料和取成品。

use mw_items::{ItemId, ItemStack};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn sandbox() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn step_ms(game: &mut VoxelGame, mut left: u64) {
    while left > 0 {
        let step = left.min(50);
        game.frame(&FrameInput::default(), step as f32 / 1000.0);
        left -= step;
    }
}

fn place(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = g.registry().lookup(name).unwrap();
    g.set_block(at, id).unwrap();
}

fn put(g: &mut VoxelGame, at: BlockPos, slot: usize, item: &str, count: u32) {
    let id: ItemId = g.items().id(item).unwrap();
    let chest = g.chest_at(at).unwrap();
    chest
        .write()
        .unwrap()
        .set_slot(slot, Some(ItemStack::new(id, count)));
}

fn count(g: &mut VoxelGame, at: BlockPos, item: &str) -> u32 {
    let id = g.items().id(item).unwrap().0;
    g.chest_at(at).unwrap().read().unwrap().count_of(id)
}

#[test]
fn each_rising_edge_crafts_once_between_two_hoppers() {
    let mut g = sandbox();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let p = g.player().body.pos;
    let at = |dy| {
        BlockPos::new(
            p.x.floor() as i32 + 2,
            p.y.floor() as i32 + dy,
            p.z.floor() as i32,
        )
    };
    let (input, crafter, output) = (at(7), at(5), at(3));
    let lever = BlockPos::new(crafter.x + 1, crafter.y, crafter.z);
    place(&mut g, output, "base:chest");
    place(&mut g, at(4), "base:hopper_floor");
    place(&mut g, crafter, "base:crafter");
    place(&mut g, at(6), "base:hopper_floor");
    place(&mut g, input, "base:chest");
    step_ms(&mut g, 100);
    put(&mut g, crafter, 4, "log", 1);
    step_ms(&mut g, 100);
    put(&mut g, input, 0, "log", 3);
    step_ms(&mut g, 4000);
    assert_eq!(count(&mut g, crafter, "log"), 4, "漏斗补进摆好样子的格");
    assert_eq!(count(&mut g, output, "plank"), 0, "没有信号不做");
    for made in [4, 8] {
        place(&mut g, lever, "base:lever_on");
        step_ms(&mut g, 2000);
        assert_eq!(count(&mut g, output, "plank"), made, "一直接通只做一份");
        place(&mut g, lever, "base:lever");
        step_ms(&mut g, 500);
    }
    assert_eq!(count(&mut g, crafter, "log"), 2);
}
