//! 存盘后重启：任务接着做，已做的不重复入账。

use super::*;
use crate::authority::wildlife::crew::save::CREWS_DOMAIN;

pub(super) fn reopen(st: &AuthorityState) -> Wildlife {
    let mut store = MemoryStore::default();
    st.wildlife.save(&mut store).unwrap();
    let all = st.wildlife.loaded.iter().copied().collect();
    let now = st.world.now_ms();
    Wildlife::open(&mut store, 0, now, &all, Default::default()).unwrap()
}

#[test]
fn unfinished_work_goes_on_after_a_restart() {
    let mut st = host(1);
    hold(&mut st, P, "dirt", 1);
    put_stock(&mut st, "dirt", 9);
    send(&mut st, P, 1, work([8, 8], [10, 10], Job::Fill(1))).unwrap();
    send(&mut st, P, 2, work([12, 8], [13, 9], Job::Dig(1))).unwrap();
    run(&mut st, 20);
    let left = st.crew_remaining(P);
    assert!(left > 0 && left < 13, "{left}");
    st.wildlife = reopen(&st);
    assert_eq!(st.crew_remaining(P), left);
    run_out(&mut st, P, 400);
    assert_eq!(st.block_at([10, 16, 10]), Some(DIRT));
    assert_eq!(st.block_at([13, 15, 9]), Some(AIR));
    assert_eq!(stock(&st, "dirt"), 4, "填掉九块，挖回四块");
}

/// 崩溃：地形和工程仓已由日志补齐，任务还是旧存档里的。
#[test]
fn stale_tasks_do_not_charge_twice() {
    let mut st = host(1);
    send(&mut st, P, 1, work([8, 8], [11, 11], Job::Dig(1))).unwrap();
    run(&mut st, 10);
    let old = reopen(&st);
    run(&mut st, 15);
    let (kept, all) = (stock(&st, "dirt"), 16);
    assert!(kept > 0 && kept < all, "{kept}");
    st.wildlife = old;
    run_out(&mut st, P, 400);
    assert_eq!(stock(&st, "dirt"), all);
}

/// 创造模式的玩家重启后还没上线，照样不扣料。
#[test]
fn an_absent_creative_player_still_needs_no_stock() {
    let mut st = host(1);
    creative(&mut st, P);
    hold(&mut st, P, "dirt", 1);
    send(&mut st, P, 1, work([8, 8], [9, 9], Job::Fill(1))).unwrap();
    run(&mut st, 1);
    st.wildlife = reopen(&st);
    st.players.state.remove(P.0);
    run_out(&mut st, P, 400);
    assert_eq!(st.block_at([9, 16, 9]), Some(DIRT));
}

#[test]
fn a_damaged_record_is_dropped_not_fatal() {
    let mut store = MemoryStore::default();
    store.write_state(CREWS_DOMAIN, &[9, 0, 0, 0, 1]).unwrap();
    let none = BTreeSet::new();
    let back = Wildlife::open(&mut store, 0, 0, &none, Default::default()).unwrap();
    let mut again = MemoryStore::default();
    back.save(&mut again).unwrap();
    assert_eq!(again.read_state(CREWS_DOMAIN).unwrap().unwrap(), [0; 4]);
}
