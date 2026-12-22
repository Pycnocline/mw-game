//! 区域建造器在单机里的接线：手持右键对框选区域作业。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn right_click_clears_then_sneak_right_click_undoes() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let items = g.shared_catalog().0;
    let mut inv = PlayerInv::new();
    let builder = items.id("area_builder_l1").unwrap();
    let cell = items.id("cell_t1").unwrap();
    inv.inv.set(0, Some(ItemStack::new(builder, 1)));
    inv.inv.set(1, Some(ItemStack::new(cell, 1)));
    let feet = g.player().body.pos;
    let at = BlockPos::new(
        feet.x.floor() as i32 + 3,
        feet.y.floor() as i32 + 3,
        feet.z.floor() as i32,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    for x in 0..3 {
        g.set_block(at.offset([x, 0, 0]), stone).unwrap();
    }
    g.select_area(at, at.offset([2, 0, 0]));
    let click = |g: &mut VoxelGame, inv: &mut PlayerInv, sneak: bool| {
        let mut input = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        input.movement.sneak = sneak;
        let mut s = Survival {
            inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(&input, 0.016, &mut s)
    };
    let frame = click(&mut g, &mut inv, false);
    assert!(
        (0..3).all(|x| g.block(at.offset([x, 0, 0])) == Some(AIR)),
        "{:?}",
        frame.notices
    );
    let stones = items.id("stone").unwrap();
    assert_eq!(inv.inv.count(stones), 3);
    assert_eq!(inv.inv.count(cell), 0);
    click(&mut g, &mut inv, true);
    assert!((0..3).all(|x| g.block(at.offset([x, 0, 0])) == Some(stone)));
    assert_eq!(inv.inv.count(stones), 0);

    // 机器搬不动：整单不做。
    let crusher = g.registry().lookup("base:crusher").unwrap();
    g.set_block(at.offset([1, 0, 0]), crusher).unwrap();
    for _ in 0..40 {
        g.frame(&FrameInput::default(), 0.016);
    }
    click(&mut g, &mut inv, false);
    assert_eq!(g.block(at), Some(stone));
    assert_eq!(g.block(at.offset([1, 0, 0])), Some(crusher));
}
