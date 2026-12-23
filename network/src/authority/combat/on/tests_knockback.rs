//! 服务端击退、400 ms 玩家攻速限制、无敌帧与爆炸击退的单元测试。

use super::ground::flag_table;
use super::step::advance;
use super::*;
use crate::authority::command::AuthorityCommand;
use crate::authority::grants::hash_ticket;
use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use crate::authority::TerrainModule;
use mw_mod_combat::host::{
    BASE_MOB_HP, FIST_DAMAGE, MOB_KINDS, MOB_SPEC, MOB_WANDERER_KIND, PLAYER_ATTACK_COOLDOWN_MS,
};
use mw_runtime::{MemoryStore, ModuleSet, Residency, WorldConfig};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

fn flat_terrain() -> BTreeMap<ChunkPos, Chunk> {
    let mut map = BTreeMap::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            let mut chunk = Chunk::default();
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(LocalPos::new(x, 4, z), BlockId(1));
                }
            }
            map.insert(ChunkPos::new(cx, 0, cz), chunk);
        }
    }
    map
}

fn make_authority() -> (
    crate::authority::state::AuthorityState,
    PlayerId,
    [u8; 32],
    u64,
    TerrainSnapshot,
) {
    let names = vec!["base:air".to_owned(), "base:dirt".to_owned()];
    let blocks = Arc::new(NameTable::from_names(names.clone()));
    let items = Arc::new(NameTable::from_names(vec!["base:bone".into()]));
    let chunks = flat_terrain();
    let snap = TerrainSnapshot {
        chunks: chunks.clone(),
        ..TerrainSnapshot::default()
    };
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*blocks).clone(), chunks));
    let world = modules
        .build(WorldConfig {
            seed: 7,
            tick_ms: 50,
            ..WorldConfig::default()
        })
        .unwrap();
    let pubs = Arc::new(RwLock::new(BTreeMap::new()));
    let mut st = crate::authority::state::AuthorityState::for_test(
        world,
        blocks,
        items,
        pubs,
        BTreeMap::new(),
    );
    st.wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        7,
        0,
        &BTreeSet::from([ChunkPos::new(0, 0, 0)]),
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    let mut host = CombatHost::new(7);
    let me = PlayerId(42);
    host.player_struck(0, me.0);
    st.combat = Some(CombatServer {
        host,
        last_ms: 0,
        hits: VecDeque::new(),
        flags: flag_table(&names).unwrap(),
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: super::sites::SiteScan::new(&names),
        owners: Default::default(),
        told: Vec::new(),
    });
    let ticket = [9u8; 32];
    st.grants
        .grant(hash_ticket(&ticket), me, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(me, None, [2.0, 5.0, 2.0], 0);
    st.ensure_player(me, &ticket, 0).unwrap();
    let mob_id = st
        .wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [3_500, 5_000, 2_000],
            Residency::Ephemeral,
        )
        .unwrap();
    (st, me, ticket, mob_id, snap)
}

#[test]
fn server_drops_second_melee_attack_within_400ms_and_applies_knockback() {
    let (mut st, me, ticket, mob_id, _) = make_authority();
    let cmd = AuthorityCommand::Attack { actor_id: mob_id };
    let who = (me, OpId(1), 0, Digest(0));
    attack::run(&mut st, &ticket, who, &cmd).expect("第一次攻击应结算");
    let after_first = st.wildlife.actor_record(mob_id).unwrap().pose;
    assert!(after_first.vel_mm_s[0] > 0, "应写入水平击退速度");
    assert!(after_first.vel_mm_s[1] > 0, "应写入竖直上抛速度");
    let hp_first = st.combat.as_ref().unwrap().host.view().enemies[&mob_id]
        .fighter
        .hp;
    assert_eq!(hp_first, BASE_MOB_HP - FIST_DAMAGE);

    // 200 ms 后（4 个 50 ms 刻）再次发起攻击：被服务端冷却直接丢弃，不扣血、不改速度。
    for _ in 0..4 {
        st.world.step().unwrap();
    }
    assert_eq!(st.world.now_ms(), 200);
    let who2 = (me, OpId(2), 200, Digest(0));
    assert!(attack::run(&mut st, &ticket, who2, &cmd).is_err());
    assert_eq!(
        st.combat.as_ref().unwrap().host.view().enemies[&mob_id]
            .fighter
            .hp,
        hp_first
    );
    assert_eq!(
        st.wildlife.actor_record(mob_id).unwrap().pose.vel_mm_s,
        after_first.vel_mm_s
    );

    // 满 400 ms 后允许再次结算。
    for _ in 0..4 {
        st.world.step().unwrap();
    }
    assert_eq!(st.world.now_ms(), PLAYER_ATTACK_COOLDOWN_MS);
    let who3 = (me, OpId(3), PLAYER_ATTACK_COOLDOWN_MS, Digest(0));
    attack::run(&mut st, &ticket, who3, &cmd).expect("冷却后应再次结算");
    assert_eq!(
        st.combat.as_ref().unwrap().host.view().enemies[&mob_id]
            .fighter
            .hp,
        hp_first - FIST_DAMAGE
    );
}

#[test]
fn server_blast_knocks_back_mob_even_without_damage() {
    let (mut st, _, _, mob_id, snap) = make_authority();
    let before = st.wildlife.actor_record(mob_id).unwrap().pose;
    st.blast_mobs(&[(mob_id, 0, [10, 0, 0], 48)]).unwrap();
    let after = st.wildlife.actor_record(mob_id).unwrap().pose;
    assert!(after.vel_mm_s[0] > 0 && after.vel_mm_s[1] > 0);
    // 推进 1 秒后位移明显增加且速度归零。
    let combat = st.combat.as_mut().unwrap();
    for step in 1..=20 {
        advance(combat, &mut st.wildlife, &snap, 0, &[], step * 50);
    }
    let landed = st.wildlife.actor_record(mob_id).unwrap().pose;
    assert!(landed.pos_mm[0] > before.pos_mm[0] + 1_500);
    assert_eq!(landed.pos_mm[1], 5_000);
    assert_eq!(landed.vel_mm_s, [0, 0, 0]);
}

#[test]
fn blast_damage_increments_hurt_seq_but_zero_damage_push_does_not() {
    let (mut st, _, _, mob_id, _) = make_authority();
    let seq = |st: &mut crate::authority::state::AuthorityState| {
        st.wildlife.encode_hurt_seqs_for_test(mob_id)
    };
    assert_eq!(seq(&mut st), 0);
    st.blast_mobs(&[(mob_id, 0, [10, 0, 0], 48)]).unwrap();
    assert_eq!(seq(&mut st), 0, "无伤害推开不应递增 hurt_seq");
    st.blast_mobs(&[(mob_id, 1, [0, 0, 0], 0)]).unwrap();
    assert_eq!(seq(&mut st), 1, "造成伤害的爆炸必须递增 hurt_seq");
}
