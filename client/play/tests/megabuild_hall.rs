//! 连厂房一起搭：在天然地面上搭汽机厂房，地下室挖出来，设备成形，已有的东西不动。

#![cfg(feature = "factory")]

use mw_play::{default_items, megabuild::MegaNotice, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn the_turbine_hall_goes_up_around_the_set_on_natural_ground() {
    let cfg = StreamConfig {
        radius_h: 6,
        radius_v: 3,
        threads: 4,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 600);
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    let at = BlockPos::new(x + 14, y, z);
    let id = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let controller = id(&g, "base:grand_turbine_controller_t6");
    g.set_block(at, controller).unwrap();
    settle(&mut g, 30);
    assert!(g.has_hall(at) && !g.has_hall(BlockPos::new(x, y, z)));

    // 前墙上先放一格玩家自己的方块，厂房要绕开它。
    let mine = BlockPos::new(at.x + 6, at.y + 3, at.z - 6);
    let block = id(&g, "base:glass");
    g.set_block(mine, block).unwrap();
    // 要立机座的一格里有水，直接填掉。
    let wet = BlockPos::new(at.x + 2, at.y - 6, at.z + 10);
    let water = id(&g, "base:water");
    g.set_block(wet, water).unwrap();
    // 地下室中间一格，开工前是地面。
    let cellar = BlockPos::new(at.x + 7, at.y - 5, at.z + 10);
    assert_ne!(g.block(cellar), Some(AIR));

    let device = g
        .structure_plan(at)
        .unwrap()
        .iter()
        .filter(|c| !c.ok)
        .count();
    let all = g.megabuild_hall(at, None);
    assert!(all > device + 5_000, "{all} / {device}");
    let done = (0..400).any(|_| {
        settle(&mut g, 1);
        g.megabuild_tick() == Some(MegaNotice::Finished)
    });
    assert!(done, "剩 {} 格", g.megabuild_remaining());
    settle(&mut g, 60);
    assert_eq!(g.structure_plan(at), None, "机组应已成形");
    assert_eq!(g.block(cellar), Some(AIR), "地下室挖空了");
    assert_eq!(g.block(mine), Some(block));
    assert_eq!(g.block(wet), Some(id(&g, "base:concrete")));

    // 设备已经成形时再按一次：没有缺的就什么也不排。
    assert_eq!(g.megabuild_hall(at, None), 0);
    // 拆掉一格屋顶再按，只补那一格。
    g.set_block(BlockPos::new(at.x + 8, at.y + 12, at.z + 20), AIR)
        .unwrap();
    settle(&mut g, 5);
    assert_eq!(g.megabuild_hall(at, None), 1);
}

/// 生存模式要从箱子里扣料，所以厂房用到的方块都得有对应物品。
#[test]
fn every_block_of_a_hall_can_be_carried() {
    let (items, _) = default_items().unwrap();
    for id in ["base:pool_core", "base:grand_turbine"] {
        for (_, block) in mw_mod_structure::hall_cells(id).unwrap() {
            let Some(name) = block else { continue };
            let item = mw_sandbox::mapping::item_for_block(&items, name);
            assert!(item.is_some(), "{name}");
        }
    }
}
