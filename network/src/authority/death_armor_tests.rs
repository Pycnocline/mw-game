//! 服务端权威护甲减伤与耐久损耗测试：减伤一致、同批损耗、无敌帧与穿透不磨损、致死与遗物共存。

use super::state::AuthorityState;
use super::terrain::TerrainModule;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_vitals::{DamageSource, VitalsRec};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

const P: PlayerId = PlayerId(1);
const SPOT: [f64; 3] = [3.5, 1.0, 3.5];

fn host() -> (AuthorityState, Arc<ItemRegistry>) {
    let names = Arc::new(NameTable::from_names(
        ["air", "stone", "lava", "water", "chest"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), mw_world::BlockId(1));
        }
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let items = Arc::new(items);
    let recipes = Arc::new(recipes);
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.players = super::players::Players::new(items.clone(), recipes);
    st.admit_player(P, None, SPOT, 0);
    let cfg = st.vitals.state.config().clone();
    let rec = VitalsRec::fresh(&cfg);
    st.vitals.state.insert(P.0, rec, 0);
    st.active_players.insert(P, 0);
    (st, items)
}

fn equip_set(st: &mut AuthorityState, items: &ItemRegistry, prefix: &str) {
    let parts = ["helmet", "chestplate", "leggings", "boots"];
    let mut core = st.players.state.core(P.0).unwrap().clone();
    for (slot, part) in parts.iter().enumerate() {
        let key = format!("{prefix}_{part}");
        let id = items.id(&key).unwrap_or_else(|| panic!("missing {key}"));
        core.active_mut()
            .armor
            .set(slot, Some(ItemStack::new(id, 1)));
    }
    st.players.state.insert(P.0, core, 0);
}

#[test]
fn authority_armor_mitigates_damage_and_wears_in_same_step() {
    let (mut st, items) = host();
    equip_set(&mut st, &items, "heavy_iron");
    let stats = st
        .players
        .state
        .core(P.0)
        .unwrap()
        .active()
        .armor_stats(&items);
    let raw = 10u32;
    let expected_taken = stats.reduce_damage(raw);
    let expected_wear = mw_items::ArmorStats::durability_wear(raw);

    st.hurt(P, raw, DamageSource::Mob(7)).unwrap();
    assert_eq!(st.vitals.rec(P.0).unwrap().health(), 20 - expected_taken);
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), expected_wear);
    }

    // 同一刻无敌时间内再命中：不扣血也不额外磨损。
    st.hurt(P, raw, DamageSource::Mob(7)).unwrap();
    assert_eq!(st.vitals.rec(P.0).unwrap().health(), 20 - expected_taken);
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), expected_wear);
    }
}

#[test]
fn authority_bypass_sources_skip_armor_and_wear() {
    let (mut st, items) = host();
    equip_set(&mut st, &items, "heavy_iron");

    st.hurt(P, 5, DamageSource::Fall).unwrap();
    assert_eq!(st.vitals.rec(P.0).unwrap().health(), 15);
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), 0);
    }

    st.world.advance(1000).unwrap();
    st.hurt(P, 4, DamageSource::Command).unwrap();
    assert_eq!(st.vitals.rec(P.0).unwrap().health(), 11);
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), 0);
    }
}

#[test]
fn authority_armor_breaks_on_lethal_or_final_hit_and_keeps_relic_flow() {
    let (mut st, items) = host();
    let helm = items.id("fiber_helmet").unwrap();
    let max_dur = items.get(helm).armor.unwrap().max_durability;
    let sand = items.id("sand").unwrap();
    let mut core = st.players.state.core(P.0).unwrap().clone();
    let worn = items
        .damage_armor(ItemStack::new(helm, 1), max_dur - 1)
        .unwrap();
    core.active_mut().armor.set(0, Some(worn));
    core.active_mut().inv.set(0, Some(ItemStack::new(sand, 8)));
    st.players.state.insert(P.0, core, 0);

    // 致死一击：头盔在同一步磨损碎裂，且遗物流程正常办完。
    st.hurt(P, 30, DamageSource::Mob(3)).unwrap();
    let rec = st.vitals.rec(P.0).unwrap();
    assert!(rec.is_dead() && rec.relic_done);
    assert!(
        st.players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(0)
            .is_none(),
        "致死一击同样应结算护甲磨损碎裂"
    );
}
