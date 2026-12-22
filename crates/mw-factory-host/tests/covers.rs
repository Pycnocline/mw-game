//! 机器面件：贴在粉碎机一个面上的推送件，和相邻箱子之间按 250 毫秒一拍搬运。
//! 预期值手算：级别 0 每秒 4 件，即每拍 1 件；级别 1 每秒 8 件，即每拍 2 件。
//! 箱子 12 铜矿加 6 煤，白名单只放铜矿时 2 秒内最多搬走 8 铜矿，煤不动。

mod cover_common;

use cover_common::*;

#[test]
fn a_pull_cover_feeds_the_machine_one_item_per_tick_and_obeys_its_whitelist() {
    let mut s = Site::open();
    // 面 0 朝 +x，正对箱子。
    let spec = cover_item(0, true, 0, &["copper_ore"]);
    assert!(s.state.industry.configurable(CRUSHER, &spec));
    s.state.industry.configure(CRUSHER, &spec).unwrap();
    s.feed();
    s.run(&[1000], 1000);
    assert_eq!(s.counts(), [4, 0, 8, 6]);
    s.run(&[1000], 1000);
    assert_eq!(s.counts(), [8, 0, 4, 6]);
}

#[test]
fn cover_progress_does_not_depend_on_how_time_is_sliced() {
    let spec = cover_item(0, true, 1, &["copper_ore"]);
    let mut seen = Vec::new();
    for steps in [&[2000][..], &[250], &[333, 97, 1000], &[1]] {
        let mut s = Site::open();
        s.state.industry.configure(CRUSHER, &spec).unwrap();
        s.feed();
        s.run(steps, 1500);
        seen.push(s.counts());
    }
    // 级别 1 每拍 2 件，1500 毫秒 6 拍，共 12 件，正好搬空箱里的铜矿。
    assert!(seen.iter().all(|c| *c == [12, 0, 0, 6]), "{seen:?}");
}

#[test]
fn removing_the_cover_stops_it_and_a_bad_setting_is_refused() {
    let mut s = Site::open();
    s.state
        .industry
        .configure(CRUSHER, &cover_item(0, true, 0, &[]))
        .unwrap();
    s.feed();
    s.run(&[250], 500);
    assert_eq!(s.counts()[0] + s.counts()[1], 2);
    s.state
        .industry
        .configure(CRUSHER, &cover_off_item(0))
        .unwrap();
    // 设置在下一次喂事件时生效，和管线一样。
    s.feed();
    s.run(&[250], 1000);
    assert_eq!(s.counts()[0] + s.counts()[1], 2);
    assert!(!s
        .state
        .industry
        .configurable(CRUSHER, &cover_item(6, true, 0, &[])));
    assert!(!s
        .state
        .industry
        .configurable(CRUSHER, &cover_item(0, true, 4, &[])));
}

#[test]
fn covers_survive_a_save_and_come_back_working() {
    let mut s = Site::open();
    let spec = cover_item(0, true, 0, &["copper_ore"]);
    s.state.industry.configure(CRUSHER, &spec).unwrap();
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    let mut fresh = Site::open();
    fresh.state.industry.load_transit(&mut store).unwrap();
    assert_eq!(fresh.state.industry.config_of(CRUSHER).last(), Some(&spec));
    fresh.feed();
    fresh.run(&[250], 1000);
    assert_eq!(fresh.counts(), [4, 0, 8, 6]);
}

#[test]
fn an_exact_meter_moves_the_set_count_once_a_second() {
    // 定量件每秒一次，每次正好 3 件：2 秒两次，箱里 12 变 6，粉碎机得 6。
    for steps in [&[1000][..], &[250], &[7, 993, 500]] {
        let mut s = Site::open();
        let spec = cover_meter_item(0, true, "exact", 3, "copper_ore");
        assert!(s.state.industry.configurable(CRUSHER, &spec));
        s.state.industry.configure(CRUSHER, &spec).unwrap();
        s.feed();
        s.run(steps, 2000);
        assert_eq!(s.counts(), [6, 0, 6, 6], "{steps:?}");
    }
}

#[test]
fn a_keep_meter_on_the_chest_drains_only_what_is_above_the_floor() {
    // 箱子保留 8 件铜矿，向粉碎机推：第一次搬 4 件，之后箱里只剩 8，不再动。
    let mut s = Site::open();
    let spec = cover_meter_item(1, false, "keep", 8, "copper_ore");
    s.state.industry.configure(CHEST, &spec).unwrap();
    s.feed();
    s.run(&[1000], 3000);
    assert_eq!(s.counts(), [4, 0, 8, 6]);
}

#[test]
fn meters_reject_bad_numbers_and_survive_a_save() {
    let mut s = Site::open();
    let bad = cover_meter_item(0, true, "exact", 17, "copper_ore");
    assert!(!s.state.industry.configurable(CRUSHER, &bad));
    let zero = cover_meter_item(0, true, "topup", 0, "copper_ore");
    assert!(!s.state.industry.configurable(CRUSHER, &zero));
    let spec = cover_meter_item(0, true, "exact", 3, "copper_ore");
    s.state.industry.configure(CRUSHER, &spec).unwrap();
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    let mut fresh = Site::open();
    fresh.state.industry.load_transit(&mut store).unwrap();
    assert_eq!(fresh.state.industry.config_of(CRUSHER).last(), Some(&spec));
}

#[test]
fn a_push_cover_follows_its_rule_and_survives_a_save() {
    let mut s = Site::open();
    s.state
        .industry
        .configure(
            CRUSHER,
            "cover:0:push:pull:0:rule=white;all;item=copper_ore",
        )
        .unwrap();
    s.feed();
    let mut mem = Mem::default();
    s.state.industry.save_transit(&mut mem).unwrap();
    let mut back = Site::open();
    back.state.industry.load_transit(&mut mem).unwrap();
    back.feed();
    assert_eq!(
        back.state.industry.config_of(CRUSHER).last().unwrap(),
        "cover:0:push:pull:0:rule=white;all;item=copper_ore"
    );
    back.run(&[250], 1000);
    let [_, coal_in, ore_left, coal_left] = back.counts();
    assert!(ore_left < 12, "铜矿该被拉走");
    assert_eq!((coal_in, coal_left), (0, 6));
}

#[test]
fn a_rule_that_picks_nothing_moves_nothing() {
    let mut s = Site::open();
    s.state
        .industry
        .configure(
            CRUSHER,
            "cover:0:push:pull:0:rule=white;all;name=没有这种东西",
        )
        .unwrap();
    s.feed();
    s.run(&[250], 2000);
    assert_eq!(s.counts(), [0, 0, 12, 6]);
}

#[test]
fn a_readout_cover_is_kept_across_a_save_and_moves_nothing() {
    let mut s = Site::open();
    s.state
        .industry
        .configure(CRUSHER, "cover:0:readout")
        .unwrap();
    s.feed();
    s.run(&[250], 2000);
    assert_eq!(s.counts(), [0, 0, 12, 6]);
    let mut mem = Mem::default();
    s.state.industry.save_transit(&mut mem).unwrap();
    let mut back = Site::open();
    back.state.industry.load_transit(&mut mem).unwrap();
    assert!(back.state.industry.covers.shows_readout(CRUSHER));
}
