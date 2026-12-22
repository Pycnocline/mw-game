//! 不挡身体的方块（火把）能放进自己站的格子；实心方块不能。

use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

/// 站在石台上低头看脚下，手持 `item` 右键一次，返回脚下那一格的方块名。
fn place_at_feet(item: &str) -> String {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let id = items.id(item).unwrap();
    inv.inv.set(0, Some(ItemStack::new(id, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let pos = game.player().body.pos;
    let feet = BlockPos::new(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    );
    let registry = game.registry();
    let stone = registry.lookup("base:stone").unwrap();
    for dx in -1..=1 {
        for dz in -1..=1 {
            game.set_block(feet.offset([dx, -1, dz]), stone).unwrap();
            for dy in 0..=2 {
                game.set_block(feet.offset([dx, dy, dz]), mw_world::AIR)
                    .unwrap();
            }
        }
    }
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    game.frame_with(&look, 0.0, &mut s);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame_with(&click, 0.0, &mut s);
    game.frame_with(&FrameInput::default(), 0.05, &mut s);
    let block = game.block(feet).unwrap();
    game.registry().def(block).unwrap().name.clone()
}

#[test]
fn a_torch_goes_into_the_cell_you_stand_in() {
    assert_eq!(place_at_feet("torch"), "base:torch_floor");
}

#[test]
fn a_solid_block_does_not() {
    assert_eq!(place_at_feet("stone"), "base:air");
}
