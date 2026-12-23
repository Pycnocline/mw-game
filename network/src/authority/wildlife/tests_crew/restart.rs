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

/// 崩溃后从开局重放日志：地形和工程仓都和崩溃前一样，一件不多一件不少。
#[test]
fn a_crash_replays_to_the_same_ground_and_stock() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = host(1);
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    send(&mut st, P, 1, work([8, 8], [11, 11], Job::Dig(3))).unwrap();
    run(&mut st, 60);
    let dug = 48 - st.crew_remaining(P);
    assert!(dug > 5, "{dug}");
    drop(st.handoff.take());
    let mut back = host(1);
    back.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    recover(&mut back, 0).unwrap();
    let cells = |st: &AuthorityState| -> Vec<_> {
        let area = (0..16 * 16 * 32).map(|i| [i % 16, i / 256, i / 16 % 16]);
        area.map(|p| st.block_at(p)).collect()
    };
    assert_eq!(cells(&back), cells(&st));
    let kept = |st: &AuthorityState| stock(st, "dirt") + stock(st, "cobble");
    assert_eq!((kept(&back), kept(&st)), (dug as u32, dug as u32));
    assert_eq!(
        back.world.revision(TERRAIN_ID),
        st.world.revision(TERRAIN_ID)
    );
    assert_eq!(back.crew_remaining(P), 0, "没存过盘就没有任务");
}

#[test]
fn a_site_with_work_left_keeps_its_chunks() {
    let mut st = host(3);
    assert!(!st.crew_holds(ChunkPos::new(2, 0, 0)));
    let far = Area {
        min: [40, 2],
        max: [41, 3],
    };
    let order = Order::Work(vec![(far, Job::Dig(1))]);
    send(&mut st, P, 1, order).unwrap();
    run(&mut st, 1);
    assert!(st.crew_holds(ChunkPos::new(2, 0, 0)), "工地没被留住");
    send(&mut st, P, 2, Order::Cancel).unwrap();
    run(&mut st, 20);
    assert_eq!(st.crew_held_count(), 0);
}
