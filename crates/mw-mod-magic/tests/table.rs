//! 注谐台站点的契约。期望值手算：一级每秒供 5 谐，二级每秒 10 谐，罐 64 与 256。

use mw_mod_magic::{InfusionTable, TableView};
use mw_runtime::sites::Site;

fn n(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

fn say(out: Vec<u8>) -> String {
    String::from_utf8(out).unwrap()
}

#[test]
fn two_essences_need_a_tank_swap() {
    let mut t = InfusionTable::place(&["1"]).unwrap();
    assert_eq!(n(t.edit("fill", &["rigid", "20"]).unwrap()), 20);
    t.edit("start", &["rigid", "8", "flow", "2"]).unwrap();
    // 第 1 秒额度 5：刚缺 8 → 3，罐 15。第 2 秒额度 5，只缺 3：罐 12，刚到齐，流还缺 2。
    assert!(t.advance(0, 1000, 0));
    assert_eq!(t.view().tank, Some((mw_magic::Essence::Rigid, 15)));
    assert!(t.advance(1000, 2000, 0));
    let v = t.view();
    assert_eq!(v.tank.unwrap().1, 12);
    assert!(!v.done);
    // 罐里还是刚，流灌不进；取空后再灌。
    assert_eq!(n(t.edit("fill", &["flow", "5"]).unwrap()), 0);
    assert_eq!(say(t.edit("drain", &["99"]).unwrap()), "rigid=12");
    assert_eq!(n(t.edit("fill", &["flow", "5"]).unwrap()), 5);
    assert!(t.edit("collect", &[]).is_err());
    t.advance(2000, 3000, 0);
    let v: TableView = t.view();
    assert!(v.done);
    assert_eq!(v.tank.unwrap().1, 3); // 流 5 减 2
    t.edit("collect", &[]).unwrap();
    assert!(t.view().missing.is_none());
    assert!(t.edit("collect", &[]).is_err());
}

#[test]
fn tank_caps_follow_tier_and_bad_arguments_fail() {
    let mut a = InfusionTable::place(&["1"]).unwrap();
    assert_eq!(n(a.edit("fill", &["heat", "100"]).unwrap()), 64);
    let mut b = InfusionTable::place(&["2"]).unwrap();
    assert_eq!(n(b.edit("fill", &["heat", "300"]).unwrap()), 256);
    assert!(InfusionTable::place(&["3"]).is_err());
    assert!(InfusionTable::place(&[]).is_err());
    assert!(a.edit("start", &["rigid", "0"]).is_err());
    assert!(a.edit("start", &["rigid", "1", "rigid", "2"]).is_err());
    a.edit("start", &["rigid", "1"]).unwrap();
    assert!(a.edit("start", &["flow", "1"]).is_err());
}

#[test]
fn carry_survives_save_and_split_steps_match_one_step() {
    // 二级每秒 10：250 毫秒额度 2.5 谐。两次 250 毫秒共 5 谐，中间存档读回结果不变。
    let make = || {
        let mut t = InfusionTable::place(&["2"]).unwrap();
        t.edit("fill", &["rigid", "50"]).unwrap();
        t.edit("start", &["rigid", "40"]).unwrap();
        t
    };
    let mut whole = make();
    whole.advance(0, 500, 0);
    let mut split = make();
    split.advance(0, 250, 0);
    let mut split = InfusionTable::decode(&split.encode()).unwrap();
    split.advance(250, 500, 0);
    assert_eq!(whole, split);
    assert_eq!(whole.view().tank.unwrap().1, 45);
    assert_eq!(whole.view().missing.unwrap().total(), 35);
    let bytes = whole.encode();
    assert!(InfusionTable::decode(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn dismantle_returns_tank_and_taken_essence() {
    let mut t = InfusionTable::place(&["1"]).unwrap();
    t.edit("fill", &["rigid", "20"]).unwrap();
    t.edit("start", &["rigid", "8"]).unwrap();
    t.advance(0, 1000, 0); // 取走 5
    assert_eq!(
        say(t.dismantle(None).unwrap()),
        "tank:rigid=15;infusion:rigid=5"
    );
}

#[test]
fn sleeps_when_idle_or_tank_empty() {
    let mut t = InfusionTable::place(&["1"]).unwrap();
    assert!(t.delay_ms(0).is_none());
    t.edit("start", &["rigid", "8"]).unwrap();
    assert!(t.delay_ms(0).is_none()); // 没罐里谐质不醒
    t.edit("fill", &["rigid", "8"]).unwrap();
    assert_eq!(t.delay_ms(250).unwrap().get(), 750);
}
