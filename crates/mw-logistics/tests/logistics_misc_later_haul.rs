//! 零散物流（后期）内容组玩法验收，第二部分：节点、同频桶、调度口、长途链路与加压流体条。
//! 期望值由 Issue 说明列独立推导：每秒一拍、4 件一包、500 毫升、4,096 件、64 格中继、
//! 长途延迟距离乘 10 毫秒、每包 16 件或 16,000 毫升。

use mw_logistics::logistics_misc_later::*;
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::tier::Heat;
use mw_logistics::Stack;

fn st(item: u32, count: u32) -> Stack {
    Stack { item, count }
}

#[test]
fn retriever_pulls_only_what_is_short() {
    let mut r = Retriever::new(0);
    r.wants = vec![(1, 6)];
    let mut target = Chest::new(2, 64);
    let mut sup = Chest::new(2, 64);
    sup.give(st(1, 100));
    sup.give(st(2, 100));
    let mut moved = 0;
    for ms in [999u64, 1_000, 2_000, 3_000] {
        let have_now = target.count_of(1);
        moved += r.run(ms, &|_| have_now, &mut target, &mut [&mut sup]);
    }
    // 目标 6 件：第一秒拉 4，第二秒缺 2 拉 2，第三秒不缺不拉。
    assert_eq!(moved, 6);
    assert_eq!(target.count_of(1), 6);
    assert_eq!(sup.count_of(1), 94);
}

#[test]
fn fluid_node_pulls_500_in_order_and_returns_refused() {
    let mut node = FluidNode::new(0);
    node.add_destination(2);
    node.add_destination(1);
    node.add_destination(2);
    let mut src = Tank::new(10_000);
    src.fill(7, 1_300).unwrap();
    let (mut a, mut b) = (Tank::new(300), Tank::new(10_000));
    // 第一秒：先给 2 号（b）500；b 全收。
    assert_eq!(
        node.run(1_000, &mut src, &mut [(1, &mut a), (2, &mut b)]),
        500
    );
    assert_eq!((a.amount(), b.amount(), src.amount()), (0, 500, 800));
    assert!(node.add_kit());
    let mut c = Tank::new(100);
    // 只有一个容量 100 的目的地时，其余 400 毫升退回来源。
    let mut node2 = FluidNode::new(0);
    node2.add_destination(1);
    assert_eq!(node2.run(1_000, &mut src, &mut [(1, &mut c)]), 100);
    assert_eq!(src.amount(), 700);
}

#[test]
fn freq_barrel_shares_by_code_and_scope() {
    let mut f = FreqBarrels::default();
    assert_eq!(
        f.insert(Scope::Public, 1000, st(1, 1)),
        Err(BarrelError::BadCode)
    );
    assert_eq!(f.insert(Scope::Public, 123, st(1, 4_000)), Ok(4_000));
    assert_eq!(f.insert(Scope::Public, 123, st(1, 500)), Ok(96));
    assert_eq!(
        f.insert(Scope::Public, 123, st(2, 1)),
        Err(BarrelError::WrongKind)
    );
    // 私人范围另一份库存，品种可以不同。
    assert_eq!(f.insert(Scope::Private(7), 123, st(2, 10)), Ok(10));
    assert_eq!(f.stock(Scope::Public, 123), Some((1, 4_096)));
    assert_eq!(f.take(Scope::Public, 123, 5_000), Some(st(1, 4_096)));
    // 清空后品种锁放开。
    assert_eq!(f.insert(Scope::Public, 123, st(2, 3)), Ok(3));
    assert_eq!(f.take(Scope::Public, 5, 1), None);
}

#[test]
fn dispatch_parts() {
    assert_eq!(signal_in(15), Some(15));
    assert_eq!(signal_in(16), None);
    assert_eq!((signal_out(0), signal_out(9), signal_out(500)), (0, 9, 15));
    assert_eq!(
        [0, 1, 2, 3].map(line_max_cells),
        [Some(64), Some(128), Some(192), None]
    );
    let mut c = Cluster::default();
    for i in 0..4 {
        assert!(c.add(&format!("tap{i}"), i));
    }
    assert!(!c.add("tap4", 4));
    assert_eq!(c.plugs()[2], ("tap2".to_owned(), 2));
}

#[test]
fn panel_and_remote_access() {
    let totals = panel_totals(&[vec![(2, 5), (1, 3)], vec![(1, 4), (3, 0)]]);
    assert_eq!(totals, vec![(1, 7), (2, 5)]);
    assert_eq!(panel_pull(&totals, 1, 10), 7);
    assert_eq!(panel_pull(&totals, 2, 3), 3);
    assert_eq!(panel_pull(&totals, 9, 3), 0);
    let mut w = RemoteWindow::default();
    assert_eq!(w.target(), None);
    w.bind([1, 2, 3]);
    assert_eq!(w.target(), Some([1, 2, 3]));
    assert!(!w.pipe_access());
    let mut a = RemoteAccessor::default();
    assert_eq!(a.open([0, 0, 0], true), None);
    a.bind([64, 0, -64]);
    assert_eq!(a.open([0, 0, 0], true), Some([64, 0, -64]));
    assert_eq!(a.open([0, 0, 0], false), None);
    assert_eq!(a.open([-1, 0, 0], true), None);
}

#[test]
fn press_conduit_and_face() {
    assert_eq!(press_segment().capacity_ml, 4_000);
    assert_eq!(PRESS_RATING, Heat::Hot);
    let mut face = PressFace::new(0);
    let (mut src, mut dst) = (Tank::new(20_000), Tank::new(20_000));
    src.fill(1, 10_000).unwrap();
    assert_eq!(face.run(499, &mut src, &mut dst), 0);
    assert_eq!(face.run(500, &mut src, &mut dst), 2_000);
    assert_eq!(face.run(2_000, &mut src, &mut dst), 6_000);
    assert_eq!(face.run(2_500, &mut src, &mut dst), 2_000);
    assert_eq!((src.amount(), dst.amount()), (0, 10_000));
    let mut other = Tank::new(10);
    other.fill(2, 5).unwrap();
    src.fill(1, 100).unwrap();
    assert_eq!(face.run(3_000, &mut src, &mut other), 0);
}

#[test]
fn longhaul_distance_and_delay() {
    assert_eq!(straight_distance([0, 0, 0], [0, 0, 0]), None);
    assert_eq!(straight_distance([0, 0, 0], [3, 0, 0]), Some(3));
    assert_eq!(straight_distance([0, 5, 0], [0, 5, -1024]), Some(1024));
    assert_eq!(straight_distance([0, 0, 0], [0, 0, 1025]), None);
    assert_eq!(straight_distance([0, 0, 0], [1, 1, 0]), None);
    assert!(ItemHaul::new(0, 0).is_none() && ItemHaul::new(1025, 0).is_none());
    assert_eq!(ItemHaul::new(100, 0).unwrap().delay_ms(), 1_000);
    assert_eq!(FluidHaul::new(1024, 0).unwrap().delay_ms(), 10_240);
}

#[test]
fn item_haul_sends_a_packet_a_second_after_the_delay() {
    let mut h = ItemHaul::new(50, 0).unwrap();
    let mut src = Chest::new(2, 64);
    src.give(st(1, 100));
    let mut dst = Chest::new(2, 64);
    // 第 1 秒发出 16 件，延迟 500 毫秒，1,500 毫秒到。
    h.run(1_499, &mut src, &mut dst);
    assert_eq!((dst.total(), h.in_flight(), src.total()), (0, 16, 84));
    h.run(1_500, &mut src, &mut dst);
    assert_eq!((dst.total(), h.in_flight()), (16, 0));
    // 切片方式不同结果相同：一次推进到 4,000 毫秒。
    let mut h2 = ItemHaul::new(50, 0).unwrap();
    let (mut s2, mut d2) = (Chest::new(2, 64), Chest::new(2, 64));
    s2.give(st(1, 100));
    h2.run(4_000, &mut s2, &mut d2);
    h.run(4_000, &mut src, &mut dst);
    assert_eq!((d2.total(), s2.total()), (dst.total(), src.total()));
    assert_eq!((d2.total(), s2.total()), (48, 36));
}

#[test]
fn haul_waits_when_the_far_side_is_full() {
    let mut h = ItemHaul::new(10, 0).unwrap();
    let mut src = Chest::new(2, 64);
    src.give(st(1, 100));
    let mut dst = Chest::new(1, 10);
    h.run(1_100, &mut src, &mut dst);
    assert_eq!((dst.total(), h.in_flight()), (10, 6));
    // 对端满了：余货在途中等，不再发新包，不丢货。
    h.run(5_000, &mut src, &mut dst);
    assert_eq!(dst.total() + h.in_flight() + src.total(), 100);
    assert_eq!(src.total(), 84);
    dst.take(10, &|_| true);
    h.run(7_000, &mut src, &mut dst);
    assert_eq!(dst.total() + h.in_flight() + src.total() + 10, 100);
}

#[test]
fn fluid_haul_moves_16000_ml_packets() {
    let mut h = FluidHaul::new(100, 0).unwrap();
    let (mut src, mut dst) = (Tank::new(100_000), Tank::new(100_000));
    src.fill(3, 40_000).unwrap();
    h.run(1_999, &mut src, &mut dst);
    assert_eq!(
        (dst.amount(), h.in_flight(), src.amount()),
        (0, 16_000, 24_000)
    );
    h.run(2_000, &mut src, &mut dst);
    assert_eq!(dst.amount(), 16_000);
    h.run(10_000, &mut src, &mut dst);
    assert_eq!(dst.amount(), 40_000);
    assert_eq!(h.in_flight() + src.amount(), 0);
}
