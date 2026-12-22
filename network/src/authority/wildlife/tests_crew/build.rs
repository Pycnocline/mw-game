//! 按图搭建：物料守恒、缺料等待、到场才扣料、撤销、权限与重启。

use super::*;
use mw_construct::BuildPlan;
use mw_world::BlockPos;

/// 平地上 `x`×`y`×4 的一块，全用同一种方块。
fn slab(x: i32, y: i32, block: BlockId) -> BuildPlan {
    let at = |i: i32| BlockPos::new(8 + i % x, 16 + i / (x * 4), 8 + i / x % 4);
    BuildPlan::new((0..x * y * 4).map(|i| (at(i), block)))
}

/// 开始搭；返回还差的格数。
fn build(st: &mut AuthorityState, plan: BuildPlan) -> usize {
    st.crew_build(P, DEPOT_AT, plan).unwrap();
    st.crew_unbuilt(P)
}

fn built(st: &AuthorityState, plan: &BuildPlan) -> usize {
    let right = |(p, b): &&(BlockPos, BlockId)| st.block_at([p.x, p.y, p.z]) == Some(*b);
    plan.cells().iter().filter(right).count()
}

fn wait_built(st: &mut AuthorityState, ticks: u32) {
    for _ in 0..ticks {
        if st.crew_unbuilt(P) == 0 {
            return;
        }
        run(st, 1);
    }
    panic!("还差 {} 格", st.crew_unbuilt(P));
}

/// 每一刻都核对：仓里少掉的正好是放下的。
#[test]
fn material_is_always_either_in_the_depot_or_in_the_wall() {
    let mut st = host(1);
    let plan = slab(8, 3, DIRT);
    put_stock(&mut st, "dirt", 100);
    assert_eq!(build(&mut st, plan.clone()), 96);
    for _ in 0..600 {
        run(&mut st, 1);
        assert_eq!(stock(&st, "dirt") as usize + built(&st, &plan), 100);
    }
    assert_eq!((built(&st, &plan), stock(&st, "dirt")), (96, 4));
    assert_eq!(st.crew_unbuilt(P), 0);
    assert!(told(&st, P).contains("搭建完成"));
    assert_eq!(units(&st), (0, 0), "搭完收工");
}

#[test]
fn a_short_depot_waits_and_nearby_chests_help() {
    let mut st = host(1);
    let plan = slab(4, 1, DIRT);
    put_stock(&mut st, "dirt", 6);
    build(&mut st, plan.clone());
    run(&mut st, 300);
    assert_eq!((built(&st, &plan), stock(&st, "dirt")), (6, 0));
    assert!(told(&st, P).contains("缺料暂停"));
    // 旁边放一个箱子，里面有剩下的料。
    let at = [6, 16, 2];
    st.land_bulk(&group(&[(at, CHEST)])).unwrap();
    let empty = Chest::from_slots(vec![None; SLOTS], st.chests.items().clone());
    st.chests.containers.insert(at, empty);
    let add = [("dirt".to_owned(), 12)];
    let stage = mw_mod_containers::supply_stage(&st.chests.containers, at, &add, None).unwrap();
    st.chests.commit(stage, 0);
    wait_built(&mut st, 400);
    let left = mw_mod_containers::supply_stock(&st.chests.containers, &[at]);
    assert_eq!((built(&st, &plan), left["dirt"]), (16, 2));
}

/// 清单里写空气的格子是要挖空的，不用料；和要放的格子排在同一批里也照常扣料。
#[test]
fn hollows_are_dug_without_material() {
    let mut st = host(1);
    let soil: Vec<_> = (8..12).map(|x| ([x, 16, 8], DIRT)).collect();
    st.land_bulk(&group(&soil)).unwrap();
    put_stock(&mut st, "dirt", 2);
    let cells = (8..12).map(|x| (BlockPos::new(x, 16, 8), AIR));
    let more = (8..10).map(|x| (BlockPos::new(x, 17, 8), DIRT));
    let plan = BuildPlan::new(cells.chain(more));
    build(&mut st, plan.clone());
    wait_built(&mut st, 300);
    assert_eq!((built(&st, &plan), stock(&st, "dirt")), (6, 0));
}

/// 飞在路上时料被拿走：一格不放，也不凭空多出料。
#[test]
fn stock_taken_mid_flight_builds_nothing() {
    let mut st = host(1);
    let plan = slab(4, 1, DIRT);
    put_stock(&mut st, "dirt", 16);
    build(&mut st, plan.clone());
    run(&mut st, 12);
    assert_eq!(built(&st, &plan), 0, "还在路上");
    let empty = Chest::from_slots(vec![None; SLOTS], st.chests.items().clone());
    st.chests.containers.insert(DEPOT_AT, empty);
    run(&mut st, 200);
    assert_eq!((built(&st, &plan), st.crew_unbuilt(P)), (0, 16));
    put_stock(&mut st, "dirt", 16);
    wait_built(&mut st, 400);
    assert_eq!((built(&st, &plan), stock(&st, "dirt")), (16, 0));
}

#[test]
fn cancelling_keeps_unused_material_in_the_depot() {
    let mut st = host(1);
    let plan = slab(8, 9, DIRT);
    put_stock(&mut st, "dirt", 288);
    build(&mut st, plan.clone());
    run(&mut st, 60);
    send(&mut st, P, 1, Order::Cancel).unwrap();
    run(&mut st, 100);
    assert_eq!(stock(&st, "dirt") as usize + built(&st, &plan), 288);
    assert!(stock(&st, "dirt") > 0);
    assert_eq!(units(&st), (0, 0));
    assert!(told(&st, P).contains("已撤销工程"));
}

/// 机器不会被盖掉；箱子放下就能用；创造模式不扣料。
#[test]
fn devices_are_spared_and_new_chests_work() {
    let mut st = host(1);
    creative(&mut st, P);
    st.land_bulk(&group(&[([8, 16, 8], MACHINE)])).unwrap();
    let cells = [(8, DIRT), (9, CHEST), (10, DIRT)];
    let plan = BuildPlan::new(cells.map(|(x, b)| (BlockPos::new(x, 16, 8), b)));
    build(&mut st, plan);
    run(&mut st, 200);
    assert_eq!(st.block_at([8, 16, 8]), Some(MACHINE));
    assert_eq!(st.block_at([10, 16, 8]), Some(DIRT));
    assert!(st.chests.containers.get([9, 16, 8]).is_some());
    assert_eq!(st.crew_unbuilt(P), 1, "拆掉机器后会接着放");
    st.land_bulk(&group(&[([8, 16, 8], AIR)])).unwrap();
    wait_built(&mut st, 200);
}

/// 下令后失去编辑权的格子不再放。
#[test]
fn cells_outside_the_players_land_are_left_alone() {
    let mut st = host(2);
    creative(&mut st, Q);
    let at = |x| BlockPos::new(x, 16, 8);
    let plan = BuildPlan::new([(at(14), DIRT), (at(17), DIRT)]);
    st.crew_build(Q, DEPOT_AT, plan).unwrap();
    run(&mut st, 300);
    assert_eq!(st.block_at([14, 16, 8]), Some(DIRT));
    assert_eq!(st.block_at([17, 16, 8]), Some(AIR));
}

#[test]
fn a_build_goes_on_after_a_restart() {
    let mut st = host(1);
    let plan = slab(8, 9, DIRT);
    put_stock(&mut st, "dirt", 288);
    build(&mut st, plan.clone());
    run(&mut st, 60);
    assert!(
        (1..288).contains(&built(&st, &plan)),
        "{}",
        built(&st, &plan)
    );
    // 连着重启两次：第二次存盘时还没对上方块表。
    st.wildlife = restart::reopen(&st);
    st.wildlife = restart::reopen(&st);
    run(&mut st, 1);
    assert!(st.crew_unbuilt(P) > 0);
    wait_built(&mut st, 600);
    assert_eq!((built(&st, &plan), stock(&st, "dirt")), (288, 0));
}

#[test]
fn building_needs_a_controller() {
    let mut st = host(1);
    assert!(send(&mut st, P, 1, Order::Build).is_err());
    assert!(told(&st, P).contains("控制器"));
}
