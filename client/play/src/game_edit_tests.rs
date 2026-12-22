//! 单机直接写回退路径：同格同方块不扣料、不返回已放置。

use crate::survival::{Hand, Mode, Survival};
use crate::{default_items, VoxelGame};
use glam::IVec3;
use mw_items::{ItemStack, PlayerInv};
use mw_player::UseAction;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn direct_place_fallback_does_not_consume_when_cell_already_has_same_block() {
    let dir = std::env::temp_dir().join(format!("mw-direct-place-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone_item = items.id("stone").unwrap();
    inv.inv.set(0, Some(ItemStack::new(stone_item, 3)));
    let stone = game.registry().lookup("base:stone").unwrap();
    let at = BlockPos::new(0, 80, 2);
    game.set_block(at, stone);
    let camera = game.player().camera();
    let mut requests = Vec::new();
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let placed = game.place_block(
        Some(UseAction::Place(IVec3::new(at.x, at.y, at.z))),
        None,
        &camera,
        Some(stone),
        Hand::Main,
        Some(&mut survival),
        &mut requests,
    );
    assert!(placed.is_none());
    assert!(requests.is_empty());
    assert_eq!(inv.inv.get(0).map(|s| s.count), Some(3));
    let _ = std::fs::remove_dir_all(&dir);
}
