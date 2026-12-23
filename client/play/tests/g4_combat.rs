//! G4 战斗闭环测试（仅在 `--features combat` 下编译）：
//! 敌怪追击并造成 `DamageSource::Mob` 伤害 -> 手持铁剑近战攻击扣血并击杀 ->
//! 掉落 `bone` -> 普通敌怪卸载后消失、精英敌怪留存 -> 存读档保留战斗状态域。

#![cfg(feature = "combat")]

mod arena_kit;

use mw_items::{Catalog, ItemStack, PlayerInv};
use mw_play::{
    combat_pack, Mode, PackConfig, Survival, VoxelGame, BONE_ITEM, COMBAT_STATE_DOMAIN, IRON_SWORD,
    MOB_WANDERER_KIND,
};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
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
    let d = std::env::temp_dir().join(format!("mw-play-combat-{tag}-{}-{n}", std::process::id()));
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

/// 让玩家看向敌怪的胸口。
fn aim_at(g: &mut VoxelGame, pos_mm: [i32; 3]) -> glam::Vec3 {
    let aim = glam::Vec3::new(
        pos_mm[0] as f32 / 1_000.0,
        pos_mm[1] as f32 / 1_000.0 + 0.9,
        pos_mm[2] as f32 / 1_000.0,
    );
    let look_dir = (aim - g.player().camera().eye.as_vec3()).normalize();
    g.player_mut().look.yaw = look_dir.x.atan2(-look_dir.z);
    g.player_mut().look.pitch = look_dir.y.clamp(-1.0, 1.0).asin();
    look_dir
}

fn build_combat_items() -> mw_items::ItemRegistry {
    let mut cat = Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(
        r#"{"items":[
          {"key":"wooden_sword","name":"木剑","category":"tool","max_stack":1,"color":10516544,"durability":60},
          {"key":"iron_sword","name":"铁剑","category":"tool","max_stack":1,"color":12895428,"durability":250},
          {"key":"bone","name":"骨头","category":"material","max_stack":64,"color":15263960}
        ]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    cat.build().unwrap().0
}

#[test]
fn combat_chase_damage_melee_kill_loot_and_residency() {
    let dir = temp_dir("lifecycle");
    let items = build_combat_items();
    let (elite_id, saved_pose, active_before_save) = {
        let mut g = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            303,
            cfg(),
            Default::default(),
            PackConfig::with_packs(vec![combat_pack()]),
        )
        .unwrap();
        settle(&mut g);
        arena_kit::flatten(&mut g);

        let feet = g.player().body.pos;
        let eye = g.player().camera().eye.as_vec3();
        let dir_vec = g.player().look.direction();

        // 1. 生成一只近距离普通敌怪（Ephemeral）并验证追击靠近与造成玩家伤害。
        let hp_before = g.vitals_view().health;
        let near = eye + dir_vec * 3.0 - glam::Vec3::Y * 1.0;
        let mob_pos = [
            (near.x * 1_000.0) as i32,
            (feet.y * 1_000.0) as i32,
            (near.z * 1_000.0) as i32,
        ];
        let mob_id = g
            .spawn_actor_kind(MOB_WANDERER_KIND, mob_pos, Some(Residency::Ephemeral))
            .expect("mob_wanderer registered");
        let start_dist = (near.x - feet.x as f32).hypot(near.z - feet.z as f32);
        let mut inv = PlayerInv::new();
        let sword = g.items().id(IRON_SWORD).unwrap();
        let bone = g.items().id(BONE_ITEM).unwrap();
        inv.inv.set(0, Some(ItemStack::new(sword, 1)));

        // 0. 新手保护：玩家还没出手，敌怪不追击也不伤人；第一击（铁剑 7 点，生命 10 剩 3）提前结束保护。
        for _ in 0..40 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.05, &mut s);
        }
        let idle = g.actor_record(mob_id).expect("mob still active");
        assert_eq!(idle.pose.pos_mm[..3], mob_pos[..3], "受保护的玩家不被追击");
        assert!(g.vitals_view().health >= hp_before, "受保护的玩家不受伤");
        aim_at(&mut g, idle.pose.pos_mm);
        for attack in [true, false] {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            let input = FrameInput {
                attack_held: attack,
                ..FrameInput::default()
            };
            g.frame_with(&input, if attack { 0.016 } else { 0.45 }, &mut s);
        }
        assert!(g.actor_record(mob_id).is_some(), "一击打不死生命 10 的敌怪");
        for _ in 0..80 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.05, &mut s);
        }
        let moved_rec = g.actor_record(mob_id).expect("mob still active");
        let end_dist = (moved_rec.pose.pos_mm[0] as f32 / 1_000.0 - g.player().body.pos.x as f32)
            .hypot(moved_rec.pose.pos_mm[2] as f32 / 1_000.0 - g.player().body.pos.z as f32);
        assert!(
            end_dist < start_dist,
            "mob should chase player (start={start_dist}, end={end_dist})"
        );
        assert!(
            g.vitals_view().health < hp_before,
            "mob should damage player via DamageSource::Mob"
        );

        // 2. 准星对准敌怪并持铁剑（伤害 7，生命 10，第 1 击已在保护测试里打出，再打 1 次击杀并掉骨头）。
        let target_pos = moved_rec.pose.pos_mm;
        let look_dir = aim_at(&mut g, target_pos);
        let info = g
            .look_actor(
                g.player().camera().eye.as_vec3().to_array(),
                look_dir.to_array(),
                5.0,
                false,
            )
            .expect("look_actor sees mob");
        assert!(info.lines.iter().any(|l| l.contains("生命")));

        for _ in 0..1 {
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
                0.016,
                &mut s,
            );
            g.frame_with(&FrameInput::default(), 0.45, &mut s);
        }
        assert!(
            g.actor_record(mob_id).is_none(),
            "mob should die after the second iron sword hit"
        );
        let bone_present = |g: &VoxelGame, inv: &PlayerInv| {
            g.loose_items().any(|d| d.item == bone.0)
                || inv.inv.slots().iter().flatten().any(|st| st.item == bone)
        };
        assert!(
            !bone_present(&g, &inv),
            "loot should wait for the 1.0 s death animation before spawning"
        );
        for _ in 0..14 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.05, &mut s);
        }
        assert!(
            bone_present(&g, &inv),
            "killed mob should drop bone after death animation finishes"
        );

        // 3. 验证普通敌怪卸载销毁、精英（Persistent）敌怪停放并存读档保留。
        let normal_id = g
            .spawn_actor_kind(MOB_WANDERER_KIND, mob_pos, Some(Residency::Ephemeral))
            .unwrap();
        let elite_id = g
            .spawn_actor_kind(
                MOB_WANDERER_KIND,
                [mob_pos[0] + 1_000, mob_pos[1], mob_pos[2]],
                Some(Residency::Persistent),
            )
            .unwrap();
        let saved_pose = g.actor_record(elite_id).unwrap().pose;
        g.allow_flight(true);
        g.set_flying(true);
        warp(
            &mut g,
            feet.x as f32 + 272.0,
            feet.y as f32 + 8.0,
            feet.z as f32 + 272.0,
        );
        assert!(
            g.actor_record(normal_id).is_none(),
            "normal ephemeral mob should despawn on unload"
        );
        assert!(
            g.actor_record(elite_id).is_none(),
            "elite persistent mob should park on unload"
        );
        assert_eq!(g.parked_actor_count(), 1, "only elite mob should be parked");
        let active_before_save = g.active_actor_count();
        g.save().unwrap();
        (elite_id, saved_pose, active_before_save)
    };

    assert!(
        mw_save::DirStore::open_readonly(&dir, &mw_world::Registry::new())
            .unwrap()
            .domain_file_name(COMBAT_STATE_DOMAIN)
            .is_some()
    );

    let reopened = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        999,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![combat_pack()]),
    )
    .unwrap();
    assert_eq!(reopened.parked_actor_count(), 1);
    assert_eq!(reopened.active_actor_count(), active_before_save);
    assert!(reopened.actor_record(elite_id).is_none());
    let _ = (elite_id, saved_pose);
    let _ = std::fs::remove_dir_all(&dir);
}
