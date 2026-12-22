//! 额外维度的箱子与主维度受同样的写入保护：装着带数据物品时，这一格不能被直接改掉。

use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

/// 在当前维度放一个装着带数据物品的箱子，再试着直接写成空气，返回是否被挡下。
fn chest_is_protected(game: &mut VoxelGame) -> bool {
    let at = game.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(at.x + 1, at.y + 2, at.z + 1);
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.0);
        if game.block(at).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let chest = game.registry().lookup("base:chest").unwrap();
    game.set_block(at, chest).unwrap();
    let plain = ItemStack::new(game.items().id("wooden_pick").unwrap(), 1);
    let tagged = game.items().with_entry(plain, "stamp", Some(vec![1]));
    let shared = game.chest_at(at).unwrap();
    assert_eq!(shared.write().unwrap().give(tagged), 1);
    let refused = game.set_block(at, AIR).is_none();
    assert_eq!(game.block(at) == Some(chest), refused);
    refused
}

#[test]
fn chests_in_every_dimension_refuse_to_be_overwritten() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(937, cfg).unwrap();
    assert!(chest_is_protected(&mut game), "主维度");
    let deep = DimensionId::parse("pack:deep").unwrap();
    game.create_dimension(DimensionDef {
        id: deep.clone(),
        pin: GeneratorPin::default(),
        spawn: None,
    })
    .unwrap();
    game.switch_dimension(&deep).unwrap();
    assert!(chest_is_protected(&mut game), "额外维度");
}
