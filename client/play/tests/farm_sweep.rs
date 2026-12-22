//! 按住右键扫过去连续开垦，潜行时一次 3×3。

#![cfg(feature = "farm")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{farm_pack, Mode, PackConfig, Survival, VoxelGame, FARMLAND_BLOCK, WOODEN_HOE};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn aim_at(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos + glam::Vec3::Y * game.player().cfg.eye_height;
    let top = glam::Vec3::new(
        target.x as f32 + 0.5,
        target.y as f32 + 0.95,
        target.z as f32 + 0.5,
    );
    let dir = (top - eye).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

#[test]
fn holding_use_tills_each_cell_swept_and_sneaking_tills_a_square() {
    let mut cat = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(
        // 物品表须与游戏里的顺序对得上，否则锄头会撞上某个方块物品的编号。
        r#"{"items":[{"key":"seed_wheat","name":"小麦种子","category":"material","max_stack":64,"color":11579472},{"key":"produce_wheat","name":"小麦","category":"material","max_stack":64,"color":14467160},{"key":"bread","name":"面包","category":"other","max_stack":64,"color":13146700},{"key":"wooden_hoe","name":"木锄","category":"tool","max_stack":1,"color":10516544,"durability":60}]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    let items = cat.build().unwrap().0;
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        101,
        cfg,
        Default::default(),
        PackConfig::with_packs(vec![farm_pack()]),
    )
    .unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = g.player().body.pos;
    let base = BlockPos::new(
        feet.x.floor() as i32 + 3,
        feet.y.floor() as i32 - 1,
        feet.z.floor() as i32,
    );
    let dirt = g.registry().lookup("base:dirt").unwrap();
    let farmland = g.registry().lookup(FARMLAND_BLOCK).unwrap();
    // 清出一块没有遮挡的平地。
    for dx in -3..=1 {
        for dz in -2..=2 {
            let at = base.offset([dx, 0, dz]);
            g.set_block(at, dirt).unwrap();
            g.set_block(at.offset([0, 1, 0]), AIR).unwrap();
            g.set_block(at.offset([0, 2, 0]), AIR).unwrap();
        }
    }
    let mut inv = PlayerInv::new();
    let hoe = items.id(WOODEN_HOE).unwrap();
    inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let held = FrameInput {
        use_held: true,
        ..FrameInput::default()
    };
    let first = base.offset([0, 0, -2]);
    let second = base.offset([0, 0, -1]);
    aim_at(&mut g, first);
    let press = FrameInput {
        use_pressed: true,
        ..held
    };
    g.frame_with(&press, 0.016, &mut survival);
    assert_eq!(g.block(first), Some(farmland));
    assert_eq!(g.block(second), Some(dirt));
    aim_at(&mut g, second);
    g.frame_with(&held, 0.016, &mut survival);
    assert_eq!(g.block(second), Some(farmland), "扫过的下一格也开垦");

    g.frame_with(&FrameInput::default(), 0.016, &mut survival);
    let center = base.offset([0, 0, 1]);
    aim_at(&mut g, center);
    let mut sneaking = press;
    sneaking.movement.sneak = true;
    g.frame_with(&sneaking, 0.016, &mut survival);
    for dx in -1..=1 {
        for dz in -1..=1 {
            let at = center.offset([dx, 0, dz]);
            assert_eq!(g.block(at), Some(farmland), "{at:?}");
        }
    }
}
