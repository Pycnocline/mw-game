//! 附着空间方块编辑单元测试。

use super::*;
use crate::default_items;
use mw_items::{ItemStack, PlayerInv};
use mw_stream::StreamConfig;

#[test]
fn fill_space_skips_same_block_without_consuming() {
    let dir = std::env::temp_dir().join(format!("mw-fill-space-{}", std::process::id()));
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
    let dirt = game.registry().lookup("base:dirt").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let plan = crate::RingPlan {
        center: [0.5, 400.0, 0.5],
        heading: 0.0,
        lap_seconds: 15.0,
        skin: [dirt, dirt, stone],
    };
    let key = game.spawn_ring(&plan).unwrap();
    let at = BlockPos::new(1, 1, 1);
    game.dim.spaces.spaces.get_mut(key).unwrap().set(at, stone);
    let mut notices = Vec::new();
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.fill_space(
        key,
        at,
        (stone, Hand::Main),
        Some(&mut survival),
        &mut notices,
    );
    assert_eq!(inv.inv.get(0).map(|s| s.count), Some(3));
    assert_eq!(game.dim.spaces.spaces.get(key).unwrap().get(at), stone);
    let _ = std::fs::remove_dir_all(&dir);
}
