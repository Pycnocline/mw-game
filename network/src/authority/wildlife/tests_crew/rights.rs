//! 谁能下令、哪些格子不能动、什么时候收工。

use super::*;
use mw_mod_containers::Access;

#[test]
fn devices_boxes_and_the_players_body_are_left_alone() {
    let mut st = host(1);
    let set = [([8, 15, 8], CHEST), ([9, 15, 8], MACHINE)];
    st.land_bulk(&group(&set)).unwrap();
    hold(&mut st, P, "dirt", 1);
    put_stock(&mut st, "dirt", 20);
    st.stand_for_test(Q, [12.5, 16.0, 12.5]);
    send(&mut st, P, 1, work([8, 8], [10, 8], Job::Dig(1))).unwrap();
    send(&mut st, P, 2, work([12, 12], [13, 12], Job::Fill(1))).unwrap();
    run_out(&mut st, P, 400);
    assert_eq!(st.block_at([8, 15, 8]), Some(CHEST));
    assert_eq!(st.block_at([9, 15, 8]), Some(MACHINE));
    assert_eq!(st.block_at([10, 15, 8]), Some(AIR));
    assert_eq!(st.block_at([12, 16, 12]), Some(AIR), "不把人埋进去");
    assert_eq!(st.block_at([13, 16, 12]), Some(DIRT));
}

#[test]
fn nobody_digs_land_that_is_not_theirs() {
    let mut st = host(2);
    send(&mut st, Q, 1, work([14, 8], [17, 8], Job::Dig(1))).unwrap();
    assert_eq!(st.crew_remaining(Q), 2, "别人的列一开始就不排");
    assert!(send(&mut st, Q, 2, work([17, 8], [18, 8], Job::Dig(1))).is_err());
    // 下令之后才失去的地，也不再动。
    send(&mut st, P, 1, work([20, 8], [21, 8], Job::Dig(1))).unwrap();
    let mut grants = AuthorityGrants::new();
    for y in [0, 1] {
        for (n, who) in [(1, P), (2, Q)] {
            let at = ChunkPos::new(0, y, 0);
            grants.grant(hash_ticket(&[n; 32]), who, 1, at).unwrap();
        }
    }
    st.grants = grants;
    run_out(&mut st, P, 400);
    run_out(&mut st, Q, 400);
    assert_eq!(st.block_at([15, 15, 8]), Some(AIR));
    for x in [16, 17, 20, 21] {
        assert_eq!(st.block_at([x, 15, 8]), Some(DIRT));
    }
}

#[test]
fn a_locked_or_missing_depot_sends_the_crew_home() {
    let mut st = host(1);
    let order = work([8, 8], [11, 11], Job::Dig(4));
    send(&mut st, Q, 1, order.clone()).unwrap();
    let mut mine = Access::placed(P.0);
    assert!(mine.install(P.0, true));
    st.chests
        .containers
        .locks
        .set(DEPOT_AT, Some(Arc::new(mine)));
    run(&mut st, 1);
    assert_eq!((st.crew_remaining(Q), units(&st)), (0, (0, 0)));
    assert!(told(&st, Q).contains("已收工"));
    assert!(send(&mut st, Q, 2, order.clone()).is_err());
    assert!(told(&st, Q).contains("不能使用这个工程仓"));
    send(&mut st, P, 1, order.clone()).unwrap();
    st.land_bulk(&group(&[(DEPOT_AT, AIR)])).unwrap();
    run(&mut st, 1);
    assert_eq!(st.crew_remaining(P), 0);
    assert!(send(&mut st, P, 2, order).is_err());
}

#[test]
fn orders_need_a_post_within_reach_and_can_be_cancelled() {
    let mut st = host(1);
    let order = work([8, 8], [11, 11], Job::Dig(4));
    st.stand_for_test(P, [14.5, 16.0, 14.5]);
    assert!(send(&mut st, P, 1, order.clone()).is_err());
    st.stand_for_test(P, [2.5, 16.0, 3.5]);
    send(&mut st, P, 2, order).unwrap();
    run(&mut st, 40);
    let left = st.crew_remaining(P);
    assert!(left > 0 && left < 64);
    send(&mut st, P, 3, Order::Cancel).unwrap();
    let rev = st.world.revision(TERRAIN_ID);
    run(&mut st, 40);
    assert_eq!((st.crew_remaining(P), units(&st)), (0, (0, 0)));
    assert_eq!(st.world.revision(TERRAIN_ID), rev);
}
