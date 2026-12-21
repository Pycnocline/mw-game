//! G4 畜牧闭环测试（仅在 `--features husbandry` 下编译）：
//! 放置饲槽 + 生成一对持久乳牛 -> 投喂触发繁殖 -> 离开 >256m（卸载区块）并推进时钟 ->
//! 返回验证 `Persistent` 动物原位唤醒 + 追赶产出牛奶 + 繁殖出生新持久生物 -> 存读档。

#![cfg(feature = "husbandry")]

use mw_items::{Catalog, ItemStack, PlayerInv};
use mw_play::{
    husbandry_pack, Mode, PackConfig, Survival, VoxelGame, ANIMAL_DAIRY_KIND, FODDER_ITEM,
    HUSBANDRY_DOMAIN, MILK_ITEM, TROUGH_BLOCK,
};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-husb-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn settle(game: &mut VoxelGame) {
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn warp(game: &mut VoxelGame, x: f32, y: f32, z: f32) {
    game.teleport(glam::Vec3::new(x, y, z));
    for _ in 0..150 {
        game.frame(&FrameInput::default(), 0.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn aim_at(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos + glam::Vec3::Y * game.player().cfg.eye_height;
    let dir = (glam::Vec3::new(
        target.x as f32 + 0.5,
        target.y as f32 + 0.5,
        target.z as f32 + 0.5,
    ) - eye)
        .normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

fn build_items() -> mw_items::ItemRegistry {
    let mut cat = Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(
        r#"{"items":[
          {"key":"trough","name":"饲槽","category":"block","max_stack":64,"color":9662020},
          {"key":"pen_fence","name":"畜栏围栏","category":"block","max_stack":64,"color":10912340},
          {"key":"fodder","name":"饲料","category":"material","max_stack":64,"color":12497240},
          {"key":"milk","name":"牛奶","category":"material","max_stack":16,"color":15790320},
          {"key":"egg","name":"鸡蛋","category":"material","max_stack":16,"color":15918020}
        ]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    cat.build().unwrap().0
}

#[test]
fn husbandry_feed_unload_restore_produce_breed_and_save() {
    let dir = temp_dir("lifecycle");
    let items = build_items();
    let (trough_pos, a1, a2, saved_pose1, saved_pose2, saved_count) = {
        let mut g = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            202,
            cfg(),
            Default::default(),
            PackConfig::with_packs(vec![husbandry_pack()]),
        )
        .unwrap();
        settle(&mut g);

        let feet = g.player().body.pos;
        let trough_pos = BlockPos::new(
            feet.x.floor() as i32 + 2,
            feet.y.floor() as i32,
            feet.z.floor() as i32,
        );
        let trough_id = g.registry().lookup(TROUGH_BLOCK).unwrap();
        // 清掉饲槽一带的花草，免得挡住瞄准的射线。
        for (dx, dz) in (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))) {
            g.set_block(trough_pos.offset([dx - 2, 0, dz]), mw_world::AIR);
        }
        g.set_block(trough_pos, trough_id).unwrap();

        let p1 = [
            trough_pos.x * 1_000 + 500,
            trough_pos.y * 1_000,
            trough_pos.z * 1_000 + 1_500,
        ];
        let p2 = [
            trough_pos.x * 1_000 + 1_500,
            trough_pos.y * 1_000,
            trough_pos.z * 1_000 + 1_500,
        ];
        let a1 = g.spawn_actor_kind(ANIMAL_DAIRY_KIND, p1, None).unwrap();
        let a2 = g.spawn_actor_kind(ANIMAL_DAIRY_KIND, p2, None).unwrap();

        let fodder = g.items().id(FODDER_ITEM).unwrap();
        let milk = g.items().id(MILK_ITEM).unwrap();
        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(ItemStack::new(fodder, 10)));

        // Step once so both animals bind to the trough pen.
        g.frame(&FrameInput::default(), 0.016);

        // Feed the trough 4 times (8_000 micro fodder: plenty for production + breeding).
        aim_at(&mut g, trough_pos);
        for _ in 0..4 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(
                &FrameInput {
                    use_pressed: true,
                    ..FrameInput::default()
                },
                0.016,
                &mut s,
            );
        }
        assert_eq!(inv.inv.get(0).map(|s| s.count), Some(6));

        // Verify look_info shows pen status (occupied 2/8).
        let hit = mw_player::Hit {
            cell: glam::IVec3::new(trough_pos.x, trough_pos.y, trough_pos.z),
            normal: glam::IVec3::Y,
            distance: 2.0,
        };
        let info = g.look_info(Some(hit), true).unwrap();
        assert!(
            info.lines
                .iter()
                .any(|l| l.contains("2/8") || l.contains("3/8")),
            "expected pen occupancy in look_info: {:?}",
            info.lines
        );

        let saved_pose1 = g.actor_record(a1).unwrap().pose;
        let saved_pose2 = g.actor_record(a2).unwrap().pose;

        // Walk >256m away so animals park, then advance clock past cycle + gestation.
        g.allow_flight(true);
        g.set_flying(true);
        warp(&mut g, feet.x + 272.0, feet.y + 8.0, feet.z + 272.0);
        assert_eq!(g.active_actor_count(), 0);
        assert_eq!(g.parked_actor_count(), 2);
        for _ in 0..30 {
            g.frame(&FrameInput::default(), 0.5);
        }

        // Return so chunk reloads with dt=0 first: persistent animals wake with EXACT poses.
        warp(&mut g, feet.x, feet.y, feet.z);
        g.set_flying(false);
        for _ in 0..400 {
            if g.active_actor_count() >= 2 {
                break;
            }
            g.frame(&FrameInput::default(), 0.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(
            g.active_actor_count() >= 3,
            "breeding should spawn offspring actor on chunk reload (active={}, parked={})",
            g.active_actor_count(),
            g.parked_actor_count()
        );
        assert_eq!(g.actor_record(a1).unwrap().pose, saved_pose1);
        assert_eq!(g.actor_record(a2).unwrap().pose, saved_pose2);

        // One survival tick flushes catch-up produce into loose items.
        {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.016, &mut s);
        }
        let has_milk = g.loose_items().any(|d| d.item == milk.0)
            || inv.inv.slots().iter().flatten().any(|st| st.item == milk);
        assert!(has_milk, "pen catch-up should produce milk");

        let count = g.active_actor_count();
        let saved_after_1 = g.actor_record(a1).unwrap().pose;
        let saved_after_2 = g.actor_record(a2).unwrap().pose;
        g.save().unwrap();
        (trough_pos, a1, a2, saved_after_1, saved_after_2, count)
    };

    assert!(
        mw_save::DirStore::open_readonly(&dir, &mw_world::Registry::new())
            .unwrap()
            .domain_file_name(HUSBANDRY_DOMAIN)
            .is_some()
    );

    // Reopen and verify all animals + pen metadata persist before stepping.
    let mut reopened = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        999,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![husbandry_pack()]),
    )
    .unwrap();
    assert_eq!(reopened.active_actor_count(), saved_count);
    assert_eq!(
        reopened.actor_record(a1).unwrap().pose.pos_mm,
        saved_pose1.pos_mm
    );
    assert_eq!(
        reopened.actor_record(a2).unwrap().pose.pos_mm,
        saved_pose2.pos_mm
    );
    settle(&mut reopened);
    let hit = mw_player::Hit {
        cell: glam::IVec3::new(trough_pos.x, trough_pos.y, trough_pos.z),
        normal: glam::IVec3::Y,
        distance: 2.0,
    };
    let info = reopened.look_info(Some(hit), true).unwrap();
    assert!(info.lines.iter().any(|l| l.contains("畜栏")));
    let _ = std::fs::remove_dir_all(&dir);
}
