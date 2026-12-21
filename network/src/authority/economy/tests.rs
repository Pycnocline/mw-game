use super::*;
use mw_runtime::{resolve_packs, MemoryStore, ENGINE_VERSION};

fn plan(with: bool) -> PackPlan {
    let manifests = if with {
        vec![mw_mod_economy::MANIFEST]
    } else {
        Vec::new()
    };
    resolve_packs(ENGINE_VERSION, &manifests).unwrap()
}

#[test]
fn only_a_plan_with_the_economy_pack_gets_a_host() {
    let mut store = MemoryStore::default();
    assert!(open(&plan(false), &mut store, 5).unwrap().is_none());
    assert!(open(&plan(true), &mut store, 5).unwrap().is_some());
}

#[test]
fn ledger_survives_a_save_and_a_reopen() {
    let mut store = MemoryStore::default();
    let mut server = open(&plan(true), &mut store, 5).unwrap().unwrap();
    server.host.elite_kill(1_000, (9, 2), (1, 0)).unwrap();
    server.save(&mut store).unwrap();
    let mut back = open(&plan(true), &mut store, 5).unwrap().unwrap();
    // 同一只怪已结算过，重开后再结算不再发袋。
    assert!(back
        .host
        .elite_kill(2_000, (9, 2), (1, 0))
        .unwrap()
        .is_empty());
}

#[test]
fn unreadable_state_refuses_to_open() {
    let mut store = MemoryStore::default();
    store.write_state(ECONOMY_STATE_DOMAIN, &[1, 2]).unwrap();
    assert!(open(&plan(true), &mut store, 5).is_err());
}

#[test]
fn elite_bag_keeps_only_what_the_player_can_take() {
    let mut store = MemoryStore::default();
    let server = open(&plan(true), &mut store, 5).unwrap().unwrap();
    // 全接受：一档袋开出一组（一件）；全拒绝：账本照样开了袋，但没有可入包的物品。
    let (ledger, gives) = server.elite_bag(1_000, (4, 2), (1, 0), |_| true);
    assert_eq!(gives.len(), 1);
    let (_, none) = server.elite_bag(1_000, (4, 2), (1, 0), |_| false);
    assert!(none.is_empty());
    // 副本换入前，原账本不动：同一只怪在原账本上仍能发袋；换入后不再发。
    let mut original = server.host.clone();
    assert_eq!(original.elite_kill(2_000, (4, 2), (1, 0)).unwrap().len(), 1);
    let mut swapped = ledger;
    assert!(swapped
        .elite_kill(2_000, (4, 2), (1, 0))
        .unwrap()
        .is_empty());
}
