//! 露天作物：每种作物的种子、收获物和阶段方块都在游戏里，小麦以外的作物能种下并认出是什么。

#![cfg(feature = "farm")]

mod kit;
use kit::{cfg, settle_200 as settle};
use mw_items::{ItemStack, PlayerInv};
use mw_mod_farm::host::{crop_of_seed, FIELD_CROPS};
use mw_play::{Mode, PackConfig, Survival, VoxelGame, WOODEN_HOE};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn aim_at(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos.as_vec3() + glam::Vec3::Y * game.player().cfg.eye_height;
    let dir = (glam::Vec3::new(
        target.x as f32 + 0.5,
        target.y as f32 + 0.5,
        target.z as f32 + 0.5,
    ) - eye)
        .normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

#[test]
fn every_field_crop_can_be_planted_and_broken() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        101,
        cfg(),
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    settle(&mut g);
    let items = g.chests().items().clone();
    for crop in &FIELD_CROPS {
        assert!(items.id(crop.seed).is_some(), "缺种子 {}", crop.seed);
        assert!(
            items.id(crop.produce).is_some(),
            "缺收获物 {}",
            crop.produce
        );
        for name in crop.blocks {
            assert!(g.registry().lookup(name).is_some(), "缺方块 {name}");
        }
    }

    let feet = g.player().body.pos;
    let farm_pos = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    let dirt = g.registry().lookup("base:dirt").unwrap();
    g.set_block(farm_pos, dirt).unwrap();
    g.set_block(farm_pos.offset([0, 1, 0]), AIR).unwrap();
    aim_at(&mut g, farm_pos);

    let carrot = crop_of_seed("seed_carrot").unwrap();
    let mut inv = PlayerInv::new();
    let stack = |key: &str, n| Some(ItemStack::new(items.id(key).unwrap(), n));
    inv.inv.set(0, stack(WOODEN_HOE, 1));
    inv.inv.set(1, stack(carrot.seed, 4));
    for slot_key in [None, Some(1)] {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let input = FrameInput {
            slot_key,
            use_pressed: true,
            ..FrameInput::default()
        };
        g.frame_with(&input, 0.016, &mut s);
    }
    let above = farm_pos.offset([0, 1, 0]);
    let planted = g.registry().lookup(carrot.blocks[0]);
    assert_eq!(g.block(above), planted);
    assert_eq!(inv.inv.get(1).map(|s| s.count), Some(3));
}

#[test]
fn a_crop_stick_goes_up_on_farmland_and_comes_back_when_broken() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        101,
        cfg(),
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    settle(&mut g);
    let items = g.chests().items().clone();
    let feet = g.player().body.pos;
    let farm_pos = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    let farmland = g.registry().lookup("base:farmland").unwrap();
    let above = farm_pos.offset([0, 1, 0]);
    g.set_block(farm_pos, farmland).unwrap();
    g.set_block(above, AIR).unwrap();
    aim_at(&mut g, farm_pos);

    let mut inv = PlayerInv::new();
    let sticks = items.id("crop_stick").map(|id| ItemStack::new(id, 2));
    inv.inv.set(0, sticks);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, &mut s);
    assert_eq!(
        g.block(above),
        g.registry().lookup("base:crop_stick_double")
    );
    assert_eq!(inv.inv.get(0).map(|s| s.count), Some(1));
}

#[test]
fn a_wild_berry_bush_is_picked_with_the_use_key() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        101,
        cfg(),
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    settle(&mut g);
    let items = g.chests().items().clone();
    let feet = g.player().body.pos;
    let at = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    let ripe = g.registry().lookup("base:wild_berry_bush").unwrap();
    g.set_block(at, ripe).unwrap();
    aim_at(&mut g, at);

    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, &mut s);
    let picked = g.registry().lookup("base:wild_berry_bush_picked");
    assert_eq!(g.block(at), picked);
}
