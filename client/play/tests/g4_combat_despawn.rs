//! 单机战斗远离消失与 64 格名额统计回归测试（仅在 `--features combat` 下编译）。

#![cfg(feature = "combat")]

use mw_items::{Catalog, PlayerInv};
use mw_mod_combat::host::MAX_HOSTILE_MOBS;
use mw_play::{combat_pack, Mode, PackConfig, Survival, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::{ActorDelta, Residency};
use mw_stream::StreamConfig;
use mw_world::environment::TimeOfDay;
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
    let d = std::env::temp_dir().join(format!("mw-play-despawn-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn build_items() -> mw_items::ItemRegistry {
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

/// 玩家周围 13 格见方铺石头、头上 14 格清空，满足刷怪半径 10 格与露天 12 格判定。
fn flatten_spawn_ring(g: &mut VoxelGame) {
    let feet = g.player().body.pos.floor().as_ivec3();
    let stone = g.registry().lookup("base:stone").unwrap();
    for x in -13..=13 {
        for z in -13..=13 {
            for y in (-1..14).rev() {
                let at = BlockPos::new(feet.x + x, feet.y + y, feet.z + z);
                g.set_block(at, if y < 0 { stone } else { AIR });
            }
        }
    }
}

#[test]
fn singleplayer_far_despawn_and_64_block_cap() {
    let dir = temp_dir("cap");
    let items = build_items();
    let mut inv = PlayerInv::new();
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        303,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![combat_pack()]),
    )
    .unwrap();
    for _ in 0..180 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    flatten_spawn_ring(&mut g);
    g.set_time_of_day(TimeOfDay::Night);
    let p = g.player().body.pos.as_vec3();
    g.set_actor_delta_capture(true);
    // 超 128 格的临时敌怪在推进后应被无掉落移除并发移除增量，而常驻敌怪保留。
    let far_eph = g
        .spawn_actor_kind(
            MOB_WANDERER_KIND,
            [
                ((p.x + 140.0) * 1_000.0) as i32,
                (p.y * 1_000.0) as i32,
                (p.z * 1_000.0) as i32,
            ],
            Some(Residency::Ephemeral),
        )
        .unwrap();
    let far_keep = g
        .spawn_actor_kind(
            MOB_WANDERER_KIND,
            [
                ((p.x + 142.0) * 1_000.0) as i32,
                (p.y * 1_000.0) as i32,
                (p.z * 1_000.0) as i32,
            ],
            Some(Residency::Persistent),
        )
        .unwrap();
    // 在 64 格外但 128 格内放满 MAX_HOSTILE_MOBS 只常驻敌怪，验证不占玩家 64 格名额。
    for i in 0..MAX_HOSTILE_MOBS {
        g.spawn_actor_kind(
            MOB_WANDERER_KIND,
            [
                ((p.x + 80.0 + i as f32) * 1_000.0) as i32,
                (p.y * 1_000.0) as i32,
                (p.z * 1_000.0) as i32,
            ],
            Some(Residency::Persistent),
        )
        .unwrap();
    }
    let _ = g.drain_actor_deltas();
    let kept_count = 1 + MAX_HOSTILE_MOBS;
    let mut saw_removed = false;
    let mut saw_spawned = false;
    for _ in 0..200 {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(&FrameInput::default(), 0.05, &mut s);
        for delta in g.drain_actor_deltas() {
            if matches!(delta, ActorDelta::Removed { id } if id == far_eph) {
                saw_removed = true;
            }
            if matches!(delta, ActorDelta::Spawned(_)) {
                saw_spawned = true;
            }
        }
        if saw_removed && (saw_spawned || g.active_actor_count() > kept_count) {
            break;
        }
    }
    assert!(
        g.actor_record(far_eph).is_none(),
        "超 128 格临时敌怪应被移除"
    );
    assert!(saw_removed, "应发出 ActorDelta::Removed 增量");
    assert!(g.actor_record(far_keep).is_some(), "常驻敌怪应保留");
    assert!(
        saw_spawned || g.active_actor_count() > kept_count,
        "64 格外满额不应阻止玩家身边刷怪"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
