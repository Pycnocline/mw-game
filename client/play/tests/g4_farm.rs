//! G4 农耕闭环测试（仅在 `--features farm` 下编译）：
//! 锄地 -> 种植小麦 -> 离开 >256m 并推进时钟 -> 返回。超出模拟距离且已卸载的
//! 耕地停住，回到附近接着长；被出生区加载票守着的耕地离开时照样生长。
//! 验证成熟阶段 -> 破坏/收割掉落小麦与种子 -> 存读档保留耕地与土壤养分。

#![cfg(feature = "farm")]

mod kit;
use kit::{cfg, settle_200 as settle};
use mw_items::{Catalog, ItemStack, PlayerInv};
use mw_play::{
    farm_pack, Mode, PackConfig, Survival, VoxelGame, CROP_STAGE_BLOCKS, FARMLAND_BLOCK,
    FARM_PLOTS_DOMAIN, PRODUCE_WHEAT, SEED_WHEAT, WOODEN_HOE,
};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-farm-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn warp(game: &mut VoxelGame, x: f32, y: f32, z: f32) {
    game.teleport(glam::Vec3::new(x, y, z));
    for _ in 0..150 {
        game.frame(&FrameInput::default(), 0.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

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

fn build_farm_items() -> mw_items::ItemRegistry {
    let mut cat = Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(mw_mod_farm::host::FARM_ITEMS_JSON, r#"{"recipes":[]}"#)
        .unwrap();
    cat.build().unwrap().0
}

#[test]
fn farm_till_plant_unload_catchup_harvest_and_save() {
    lifecycle(true);
}

#[test]
fn rain_only_while_away_is_applied_before_reload() {
    lifecycle(false);
}

fn lifecycle(irrigated: bool) {
    let dir = temp_dir("lifecycle");
    let items = build_farm_items();
    let (farm_pos, saved_look) = {
        let mut g = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            101,
            cfg(),
            Default::default(),
            PackConfig::with_packs(vec![farm_pack()]),
        )
        .unwrap();
        settle(&mut g);
        // 灌溉场景撤掉出生区加载票，让农田能卸载；降雨场景保留它。
        if irrigated {
            g.set_spawn_load_radius(0).unwrap();
        }

        let feet = g.player().body.pos;
        let farm_pos = BlockPos::new(
            feet.x.floor() as i32 + 2,
            feet.y.floor() as i32,
            feet.z.floor() as i32,
        );
        let dirt = g.registry().lookup("base:dirt").unwrap();
        let water = g
            .registry()
            .lookup("base:water")
            .or_else(|| g.registry().lookup("base:water_source"))
            .expect("base water block exists");
        let farmland = g.registry().lookup(FARMLAND_BLOCK).unwrap();
        let crop_s1 = g.registry().lookup(CROP_STAGE_BLOCKS[0]).unwrap();
        let crop_s4 = g.registry().lookup(CROP_STAGE_BLOCKS[3]).unwrap();

        g.set_block(farm_pos, dirt).unwrap();
        g.set_block(farm_pos.offset([0, 1, 0]), AIR).unwrap();
        if irrigated {
            g.set_block(farm_pos.offset([1, 0, 0]), water).unwrap();
        }
        aim_at(&mut g, farm_pos);

        // 1. 锄地：木锄右键泥土 -> 耕地。
        let hoe = g.items().id(WOODEN_HOE).unwrap();
        let seed = g.items().id(SEED_WHEAT).unwrap();
        let produce = g.items().id(PRODUCE_WHEAT).unwrap();
        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
        inv.inv.set(1, Some(ItemStack::new(seed, 4)));
        {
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
        assert_eq!(
            g.block(farm_pos),
            Some(farmland),
            "dirt should turn into farmland"
        );

        // 2. 种植：种子右键耕地 -> stage 1 小麦并消耗 1 颗种子。
        {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(
                &FrameInput {
                    slot_key: Some(1),
                    use_pressed: true,
                    ..FrameInput::default()
                },
                0.016,
                &mut s,
            );
        }
        assert_eq!(g.block(farm_pos.offset([0, 1, 0])), Some(crop_s1));
        assert_eq!(inv.inv.get(1).map(|s| s.count), Some(3));

        let crop_hit = mw_player::Hit {
            cell: glam::IVec3::new(farm_pos.x, farm_pos.y + 1, farm_pos.z),
            normal: glam::IVec3::Y,
            distance: 2.0,
        };
        if !irrigated {
            let info = g.look_info(Some(crop_hit), true).unwrap();
            assert!(info.lines.iter().any(|l| l.contains("缺水")));
        }
        // 3. 离开 >256m 并推进模拟时钟 >45 秒（飞行避免随机地形摔落或窒息）。
        g.allow_flight(true);
        g.set_flying(true);
        warp(
            &mut g,
            feet.x as f32 + 272.0,
            feet.y as f32 + 8.0,
            feet.z as f32 + 272.0,
        );
        assert_eq!(
            g.block(farm_pos).is_none(),
            irrigated,
            "only the farm without a load ticket should unload"
        );
        if !irrigated {
            g.set_weather("rain").unwrap();
        }
        for _ in 0..90 {
            g.frame(&FrameInput::default(), 0.55);
        }

        if !irrigated {
            g.set_weather("clear").unwrap();
            g.frame(&FrameInput::default(), 0.016);
            assert!(g.block(farm_pos).is_some());
        }

        // 4. 返回时天气已变晴。重新加载的作物方块应显示成熟。
        warp(&mut g, feet.x as f32, feet.y as f32, feet.z as f32);
        g.set_flying(false);
        if irrigated {
            // 离开期间超出模拟距离：进度保留但不增长，回到附近才继续。
            assert_eq!(g.block(farm_pos.offset([0, 1, 0])), Some(crop_s1));
            for _ in 0..90 {
                g.frame(&FrameInput::default(), 0.55);
            }
        }
        for _ in 0..400 {
            if g.block(farm_pos.offset([0, 1, 0])) == Some(crop_s4) {
                break;
            }
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            g.block(farm_pos.offset([0, 1, 0])),
            Some(crop_s4),
            "crop should reach mature stage 4"
        );

        let info = g.look_info(Some(crop_hit), true).unwrap();
        assert!(info.lines.iter().any(|l| l.contains("已成熟")));
        let nutrient_line = info
            .lines
            .iter()
            .find(|l| l.contains("土壤养分"))
            .cloned()
            .expect("look_info shows soil nutrient");
        assert!(
            nutrient_line.contains("96/100"),
            "nutrient should decrease during growth"
        );

        // 6. 破坏成熟作物：掉落小麦与种子。
        aim_at(&mut g, farm_pos.offset([0, 1, 0]));
        let _ = {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(
                &FrameInput {
                    attack_held: true,
                    ..FrameInput::default()
                },
                0.05,
                &mut s,
            )
        };
        let has_produce = g.loose_items().any(|d| d.item == produce.0)
            || inv
                .inv
                .slots()
                .iter()
                .flatten()
                .any(|st| st.item == produce);
        let has_seed_drop = g.loose_items().any(|d| d.item == seed.0)
            || inv.inv.get(1).is_some_and(|st| st.count > 3);
        assert!(
            has_produce,
            "harvesting mature crop should drop produce_wheat"
        );
        assert!(
            has_seed_drop,
            "harvesting mature crop should drop seed_wheat"
        );

        g.save().unwrap();
        (farm_pos, nutrient_line)
    };

    assert!(
        mw_save::DirStore::open_readonly(&dir, &mw_world::Registry::new())
            .unwrap()
            .domain_file_name(FARM_PLOTS_DOMAIN)
            .is_some()
    );

    // 7. 重开存档验证耕地与土壤养分保留。
    let mut reopened = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        999,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![farm_pack()]),
    )
    .unwrap();
    settle(&mut reopened);
    let hit = mw_player::Hit {
        cell: glam::IVec3::new(farm_pos.x, farm_pos.y, farm_pos.z),
        normal: glam::IVec3::Y,
        distance: 2.0,
    };
    let info = reopened.look_info(Some(hit), true).unwrap();
    assert!(
        info.lines.iter().any(|l| l == &saved_look),
        "reopened plot should keep exact nutrient: expected {saved_look}, got {:?}",
        info.lines
    );
    let _ = std::fs::remove_dir_all(&dir);
}
