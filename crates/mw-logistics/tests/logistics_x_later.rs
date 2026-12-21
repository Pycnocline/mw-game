//! 零散物流内容组玩法验收：读分片，驱动 `logistics_x_later`。
//! 期望值由 Issue 说明列独立推导：只沿箭头、拾取管只吸不喷、阀门件三种模式、
//! 三位频码 000 至 999、状态灯强度 0 至 15。

use mw_logistics::logistics_x_later::*;
use mw_logistics::pump::{Drive, Power};
use mw_logistics::store::{Chest, Tank};
use mw_logistics::{Blocked, Stack};
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

struct Grid(u32);

impl Power for Grid {
    fn draw(&mut self, units: u32) -> bool {
        let ok = self.0 >= units;
        if ok {
            self.0 -= units;
        }
        ok
    }
}

#[test]
fn shard_ids_equal_plan() {
    let shard = data("shards/logistics-x-later/shard.json");
    let plan = data("shard-plan.json");
    assert_eq!(shard_ids(&shard), plan_ids(&plan, "logistics-x-later"));
    assert_eq!(shard_ids(&shard).len(), 17);
    assert!(shard.contains(&format!("\"code_max\": {FREQ_MAX}")));
    assert!(data("shards/logistics-x-later/README.md").contains("待设计"));
}

#[test]
fn lock_owner_and_authorised_only() {
    let mut l = Lock::new(1);
    assert!(l.allows(Actor::Player(1)));
    assert!(!l.allows(Actor::Player(2)));
    assert!(!l.allows(Actor::Device(7)));
    assert!(!l.grant(2, Actor::Player(2)), "only the owner grants");
    assert!(l.grant(1, Actor::Player(2)));
    assert!(l.grant(1, Actor::Device(7)));
    assert!(l.allows(Actor::Player(2)) && l.allows(Actor::Device(7)));
    // 玩家编号与设备编号互不相通。
    assert!(!l.allows(Actor::Device(2)));
    assert!(!l.revoke(2, Actor::Player(2)));
    assert!(l.revoke(1, Actor::Player(2)));
    assert!(!l.allows(Actor::Player(2)));
}

#[test]
fn one_way_only_along_the_arrow() {
    assert!(OneWay::new([0, 0, 0]).is_none());
    assert!(OneWay::new([1, 1, 0]).is_none());
    assert!(OneWay::new([2, 0, 0]).is_none());
    let w = OneWay::new([0, 0, -1]).unwrap();
    assert!(w.allows([0, 0, -1]));
    assert!(!w.allows([0, 0, 1]));
    assert!(!w.allows([1, 0, 0]));
}

#[test]
fn pickup_absorbs_and_leaves_the_rest() {
    let mut drops = vec![Stack { item: 1, count: 5 }, Stack { item: 2, count: 4 }];
    let mut line = Chest::new(1, 6);
    // 只有一格、每格 6 件：先装物品 1 的 5 件，物品 2 进不去。
    assert_eq!(absorb(&mut drops, &mut line), 5);
    assert_eq!(drops, vec![Stack { item: 2, count: 4 }]);
    // 不向外喷出：线里的货原样不动。
    assert_eq!(line.count_of(1), 5);
    assert_eq!(absorb(&mut Vec::new(), &mut line), 0);
}

#[test]
fn fluid_filter_and_branching() {
    let a = FluidFilter {
        whitelist: vec![1, 2],
    };
    let b = FluidFilter { whitelist: vec![3] };
    let empty = FluidFilter::default();
    assert!(a.passes(2) && !a.passes(3));
    assert!(!empty.passes(1));
    let branches = [a, b];
    assert_eq!(pick_branch(&branches, 3), Some(1));
    assert_eq!(pick_branch(&branches, 1), Some(0));
    assert_eq!(pick_branch(&branches, 9), None);
}

fn full_tank(fluid: u32, ml: u32) -> Tank {
    let mut t = Tank::new(10_000);
    t.fill(fluid, ml).unwrap();
    t
}

#[test]
fn extractor_motor_pulses_on_the_second() {
    let mut x = FluidExtractor::started(Drive::Motor, 300, 0);
    let (mut src, mut dst) = (full_tank(1, 1000), Tank::new(10_000));
    let mut grid = Grid(100);
    assert_eq!(x.run(999, &mut src, &mut dst, &mut grid), 0);
    assert_eq!(x.run(3000, &mut src, &mut dst, &mut grid), 900);
    assert_eq!(grid.0, 100 - 3 * 2);
    // 最后一脉冲只剩 100 毫升。
    assert_eq!(x.run(4000, &mut src, &mut dst, &mut grid), 100);
    assert_eq!(x.run(5000, &mut src, &mut dst, &mut grid), 0);
    assert_eq!(dst.amount(), 1000);
}

#[test]
fn extractor_failed_pulse_costs_nothing() {
    let mut x = FluidExtractor::started(Drive::Motor, 300, 0);
    let (mut src, mut dst) = (full_tank(1, 1000), Tank::new(10_000));
    assert_eq!(
        x.pulse(&mut src, &mut dst, &mut Grid(1)),
        Err(Blocked::NoPower)
    );
    assert_eq!(src.amount(), 1000);
    let mut other = full_tank(2, 10);
    assert_eq!(
        x.pulse(&mut src, &mut other, &mut Grid(9)),
        Err(Blocked::FluidMismatch)
    );
    assert_eq!(
        x.pulse(&mut Tank::new(5), &mut dst, &mut Grid(9)),
        Err(Blocked::SourceEmpty)
    );
}

#[test]
fn extractor_clockwork_and_hand() {
    let mut x = FluidExtractor::started(Drive::Clockwork { turns: 0 }, 500, 0);
    let (mut src, mut dst) = (full_tank(1, 5000), Tank::new(10_000));
    let mut g = Grid(0);
    assert_eq!(
        x.pulse(&mut src, &mut dst, &mut g),
        Err(Blocked::NeedsWinding)
    );
    assert_eq!(x.wind(25, 10_000), 20);
    assert_eq!(x.run(11_999, &mut src, &mut dst, &mut g), 500);
    assert_eq!(x.run(12_000, &mut src, &mut dst, &mut g), 500);
    let mut hand = FluidExtractor::started(Drive::Hand, 400, 0);
    assert_eq!(hand.run(100_000, &mut src, &mut dst, &mut g), 0);
    assert_eq!(hand.pulse(&mut src, &mut dst, &mut g), Ok(400));
}

#[test]
fn face_valve_modes() {
    assert!(FaceMode::InOnly.allows_insert() && !FaceMode::InOnly.allows_extract());
    assert!(FaceMode::OutOnly.allows_extract() && !FaceMode::OutOnly.allows_insert());
    assert!(!FaceMode::Closed.allows_insert() && !FaceMode::Closed.allows_extract());
}

#[test]
fn disk_copies_one_program() {
    let mut a = Disk::default();
    let mut b = Disk::default();
    assert!(!a.copy_to(&mut b));
    a.write(vec![1, 2, 3]);
    assert!(a.copy_to(&mut b));
    assert_eq!(b.program(), Some(&[1u8, 2, 3][..]));
    b.write(vec![9]);
    assert_eq!(
        a.program(),
        Some(&[1u8, 2, 3][..]),
        "copies are independent"
    );
}

#[test]
fn pouch_code_and_charge() {
    let mut p = Pouch::default();
    assert_eq!(p.open(1), Err(PouchError::NoCode));
    assert!(!p.set_code(1000));
    assert!(p.set_code(999));
    assert_eq!(p.open(5), Err(PouchError::NoCharge));
    p.charge(12);
    assert_eq!(p.open(5), Ok(999));
    assert_eq!(p.charge_left(), 7);
    assert!(p.set_code(0));
    assert_eq!(p.open(7), Ok(0));
    assert_eq!(p.charge_left(), 0);
}

#[test]
fn skin_and_lamp() {
    let mut s = Skin::default();
    assert_eq!((s.facade(), s.band()), (None, None));
    s.set_facade(42);
    s.set_band(3);
    assert_eq!((s.facade(), s.band()), (Some(42), Some(3)));
    s.clear_facade();
    assert_eq!((s.facade(), s.band()), (None, Some(3)));
    assert_eq!(lamp_level(0), None);
    assert_eq!(lamp_level(1), Some(1));
    assert_eq!(lamp_level(15), Some(15));
    assert_eq!(lamp_level(200), Some(15));
}
