//! 服务端临时敌怪远离消失与按玩家 64 格分别统计刷怪名额的测试。

use super::step::advance;
use super::*;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_combat::host::{
    should_despawn_roll, MAX_HOSTILE_MOBS, MOB_KINDS, MOB_SPEC, MOB_WANDERER_KIND,
};
use mw_runtime::{MemoryStore, Residency};
use mw_session::PlayerId;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeSet;

const SEED: i64 = 42;
const NIGHT: u8 = 15;

fn names() -> Vec<String> {
    ["base:air", "base:dirt"].map(String::from).into()
}

fn flat_at(chunks: &[ChunkPos]) -> TerrainSnapshot {
    let mut snap = TerrainSnapshot::default();
    for &c in chunks {
        let mut chunk = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(LocalPos::new(x, 0, z), BlockId(1));
            }
        }
        snap.chunks.insert(c, chunk);
    }
    snap
}

fn server(seed: i64, loaded: &[ChunkPos]) -> (CombatServer, Wildlife) {
    let wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        seed,
        0,
        &loaded.iter().copied().collect::<BTreeSet<_>>(),
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    let combat = CombatServer {
        host: CombatHost::new(seed as u64),
        last_ms: 0,
        hits: VecDeque::new(),
        flags: ground::flag_table(&names()).unwrap(),
        weather: WeatherRegistry::new(),
        passive: Default::default(),
        sites: super::sites::SiteScan::new(&names()),
        owners: Default::default(),
        told: Vec::new(),
    };
    (combat, wildlife)
}

#[test]
fn server_far_despawn_removes_ephemeral_without_kill() {
    let loaded = [ChunkPos::new(0, 0, 0), ChunkPos::new(10, 0, 0)];
    let (mut combat, mut wildlife) = server(SEED, &loaded);
    let snap = flat_at(&loaded);
    let me = PlayerId(1);
    let eph = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [160_500, 1_000, 500],
            Residency::Ephemeral,
        )
        .unwrap();
    let keep = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [162_500, 1_000, 500],
            Residency::Persistent,
        )
        .unwrap();
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        NIGHT,
        &[(me, [0.5, 1.0, 0.5])],
        1_000,
    );
    assert!(
        wildlife.actor_record(eph).is_none(),
        "超 128 格临时怪应被移除"
    );
    assert!(!combat.host.view().enemies.contains_key(&eph));
    assert!(wildlife.actor_record(keep).is_some(), "常驻怪必须保留");
    assert_eq!(combat.host.view().kills, 0);
}

#[test]
fn server_cap_is_counted_per_player_within_64_blocks() {
    let p_a = PlayerId(1);
    let p_b = PlayerId(2);
    // 两名玩家相距 160 格（> 128 格）。
    let mut loaded = Vec::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            loaded.push(ChunkPos::new(cx, 0, cz));
            loaded.push(ChunkPos::new(cx + 10, 0, cz));
        }
    }
    let (mut combat, mut wildlife) = server(SEED, &loaded);
    let snap = flat_at(&loaded);
    // 玩家 A 周围 64 格内放满 MAX_HOSTILE_MOBS 只敌怪。
    for i in 0..MAX_HOSTILE_MOBS as i32 {
        wildlife
            .spawn_with(
                MOB_WANDERER_KIND,
                [2_500 + i * 2_000, 1_000, 500],
                Residency::Persistent,
            )
            .unwrap();
    }
    let pos_a = [0.5, 1.0, 0.5];
    let pos_b = [160.5, 1.0, 0.5];
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        NIGHT,
        &[(p_a, pos_a), (p_b, pos_b)],
        5_000,
    );
    let near_b = wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .filter(|(_, pose)| pose.pos_mm[0] > 100_000)
        .count();
    assert_eq!(near_b, 1, "玩家 A 满额不应阻挡玩家 B 附近刷怪");
    assert_eq!(combat.host.view().spawn_counter, 1);
}

#[test]
fn server_mid_range_despawn_matches_shared_host_seed_roll() {
    let loaded = [ChunkPos::new(0, 0, 0), ChunkPos::new(3, 0, 0)];
    let (mut combat, mut wildlife) = server(SEED, &loaded);
    let snap = flat_at(&loaded);
    let me = PlayerId(1);
    let mob_id = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [50_500, 1_000, 500],
            Residency::Ephemeral,
        )
        .unwrap();
    let hit_sec = (0u64..500)
        .find(|&sec| should_despawn_roll(SEED as u64, mob_id, sec))
        .expect("500 秒内应命中");
    let players = [(me, [0.5, 1.0, 0.5])];
    advance(&mut combat, &mut wildlife, &snap, NIGHT, &players, 0);
    assert!(wildlife.actor_record(mob_id).is_some());
    for sec in 0..hit_sec {
        let t = 30_000 + (sec + 1) * 1_000;
        advance(&mut combat, &mut wildlife, &snap, NIGHT, &players, t);
        assert!(
            wildlife.actor_record(mob_id).is_some(),
            "第 {sec} 秒不应移除"
        );
    }
    let hit_t = 30_000 + (hit_sec + 1) * 1_000;
    advance(&mut combat, &mut wildlife, &snap, NIGHT, &players, hit_t);
    assert!(wildlife.actor_record(mob_id).is_none(), "命中秒应被移除");
    assert_eq!(combat.host.view().kills, 0);
}
