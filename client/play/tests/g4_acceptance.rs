//! G4 端到端综合验收测试（农耕 + 畜牧 + 战斗 + 离区追赶 + 存读档）。

#![cfg(all(feature = "farm", feature = "husbandry", feature = "combat"))]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    default_items, Mode, Survival, VoxelGame, ANIMAL_DAIRY_KIND, BONE_ITEM, COMBAT_STATE_DOMAIN,
    CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PLOTS_DOMAIN, FODDER_ITEM, HUSBANDRY_DOMAIN,
    IRON_SWORD, MILK_ITEM, MOB_WANDERER_KIND, PRODUCE_WHEAT, SEED_WHEAT, TROUGH_BLOCK, WOODEN_HOE,
};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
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
    let d = std::env::temp_dir().join(format!("mw-play-g4-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn settle(game: &mut VoxelGame) {
    for _ in 0..180 {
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

fn aim_at_vec(game: &mut VoxelGame, aim: glam::Vec3) {
    let dir = (aim - game.player().camera().eye.as_vec3()).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

#[test]
fn g4_farm_husbandry_combat_end_to_end() {
    let dir = temp_dir("e2e");
    let (items, _) = default_items().unwrap();
    let (farm_pos, trough_pos, cow_a, cow_b) = {
        let mut g = VoxelGame::open(Some(dir.clone()), 2026, cfg()).unwrap();
        settle(&mut g);

        let feet = g.player().body.pos;
        let farm_pos = BlockPos::new(
            feet.x.floor() as i32 + 2,
            feet.y.floor() as i32,
            feet.z.floor() as i32,
        );
        let trough_pos = farm_pos.offset([0, 0, 2]);
        let dirt = g.registry().lookup("base:dirt").unwrap();
        let water = g
            .registry()
            .lookup("base:water")
            .or_else(|| g.registry().lookup("base:water_source"))
            .unwrap();
        let farmland = g.registry().lookup(FARMLAND_BLOCK).unwrap();
        let crop_s4 = g.registry().lookup(CROP_STAGE_BLOCKS[3]).unwrap();
        let trough = g.registry().lookup(TROUGH_BLOCK).unwrap();

        // 清掉农场一带的花草，免得挡住瞄准的射线。
        for (dx, dz) in (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))) {
            g.set_block(farm_pos.offset([dx, 0, dz]), AIR);
        }
        g.set_block(farm_pos, dirt).unwrap();
        g.set_block(farm_pos.offset([0, 1, 0]), AIR).unwrap();
        g.set_block(farm_pos.offset([1, 0, 0]), water).unwrap();
        g.set_block(trough_pos, trough).unwrap();

        let cow_a = g
            .spawn_actor_kind(
                ANIMAL_DAIRY_KIND,
                [
                    trough_pos.x * 1_000 + 500,
                    trough_pos.y * 1_000,
                    trough_pos.z * 1_000 + 1_500,
                ],
                None,
            )
            .unwrap();
        let cow_b = g
            .spawn_actor_kind(
                ANIMAL_DAIRY_KIND,
                [
                    trough_pos.x * 1_000 + 1_500,
                    trough_pos.y * 1_000,
                    trough_pos.z * 1_000 + 1_500,
                ],
                None,
            )
            .unwrap();

        let hoe = items.id(WOODEN_HOE).unwrap();
        let seed = items.id(SEED_WHEAT).unwrap();
        let produce = items.id(PRODUCE_WHEAT).unwrap();
        let fodder = items.id(FODDER_ITEM).unwrap();
        let milk = items.id(MILK_ITEM).unwrap();
        let sword = items.id(IRON_SWORD).unwrap();
        let bone = items.id(BONE_ITEM).unwrap();

        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
        inv.inv.set(1, Some(ItemStack::new(seed, 4)));
        inv.inv.set(2, Some(ItemStack::new(fodder, 8)));
        inv.inv.set(3, Some(ItemStack::new(sword, 1)));

        // 1. 锄地 + 种麦。
        aim_at_vec(
            &mut g,
            glam::Vec3::new(
                farm_pos.x as f32 + 0.5,
                farm_pos.y as f32 + 0.5,
                farm_pos.z as f32 + 0.5,
            ),
        );
        for slot in [0, 1] {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(
                &FrameInput {
                    slot_key: Some(slot),
                    use_pressed: true,
                    ..FrameInput::default()
                },
                0.016,
                &mut s,
            );
        }
        assert_eq!(g.block(farm_pos), Some(farmland));

        // 2. 投喂饲槽并触发繁殖。
        aim_at_vec(
            &mut g,
            glam::Vec3::new(
                trough_pos.x as f32 + 0.5,
                trough_pos.y as f32 + 0.5,
                trough_pos.z as f32 + 0.5,
            ),
        );
        for _ in 0..4 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(
                &FrameInput {
                    slot_key: Some(2),
                    use_pressed: true,
                    ..FrameInput::default()
                },
                0.016,
                &mut s,
            );
        }

        // 3. 击杀一只近距离敌怪并掉落骨头。
        let mob_pos = [
            (feet.x * 1_000.0) as i32 - 2_000,
            feet.y.floor() as i32 * 1_000,
            (feet.z * 1_000.0) as i32,
        ];
        let mob_id = g
            .spawn_actor_kind(MOB_WANDERER_KIND, mob_pos, Some(Residency::Ephemeral))
            .unwrap();
        let rec = g.actor_record(mob_id).unwrap();
        aim_at_vec(
            &mut g,
            glam::Vec3::new(
                rec.pose.pos_mm[0] as f32 / 1_000.0,
                rec.pose.pos_mm[1] as f32 / 1_000.0 + 0.9,
                rec.pose.pos_mm[2] as f32 / 1_000.0,
            ),
        );
        for _ in 0..2 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(
                &FrameInput {
                    slot_key: Some(3),
                    attack_held: true,
                    ..FrameInput::default()
                },
                0.016,
                &mut s,
            );
            g.frame_with(&FrameInput::default(), 0.45, &mut s);
        }
        assert!(g.actor_record(mob_id).is_none());
        for _ in 0..14 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.05, &mut s);
        }
        assert!(
            g.loose_items().any(|d| d.item == bone.0)
                || inv.inv.slots().iter().flatten().any(|st| st.item == bone)
        );

        // 4. 离开 >256m 并推进时钟 >45s。
        g.allow_flight(true);
        g.set_flying(true);
        warp(
            &mut g,
            feet.x as f32 + 272.0,
            feet.y as f32 + 8.0,
            feet.z as f32 + 272.0,
        );
        assert!(g.block(farm_pos).is_none());
        for _ in 0..90 {
            g.frame(&FrameInput::default(), 0.55);
        }

        // 5. 返回触发追赶：小麦成熟、乳牛唤醒+产奶+繁殖出第 3 头牛。
        warp(&mut g, feet.x as f32, feet.y as f32, feet.z as f32);
        g.set_flying(false);
        for _ in 0..400 {
            if g.block(farm_pos.offset([0, 1, 0])) == Some(crop_s4) && g.active_actor_count() >= 3 {
                break;
            }
            g.frame(&FrameInput::default(), 0.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(g.block(farm_pos.offset([0, 1, 0])), Some(crop_s4));
        assert!(g.active_actor_count() >= 3);
        {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.016, &mut s);
        }
        assert!(
            g.loose_items().any(|d| d.item == milk.0)
                || inv.inv.slots().iter().flatten().any(|st| st.item == milk)
        );
        let _ = produce;
        g.save().unwrap();
        (farm_pos, trough_pos, cow_a, cow_b)
    };

    let ro = mw_save::DirStore::open_readonly(&dir, &mw_world::Registry::new()).unwrap();
    for domain in [FARM_PLOTS_DOMAIN, HUSBANDRY_DOMAIN, COMBAT_STATE_DOMAIN] {
        assert!(
            ro.domain_file_name(domain).is_some(),
            "missing domain {domain}"
        );
    }
    drop(ro);

    let reopened = VoxelGame::open(Some(dir.clone()), 999, cfg()).unwrap();
    assert!(reopened.active_actor_count() >= 3);
    assert!(reopened.actor_record(cow_a).is_some());
    assert!(reopened.actor_record(cow_b).is_some());
    let _ = (farm_pos, trough_pos);
    let _ = std::fs::remove_dir_all(&dir);
}
