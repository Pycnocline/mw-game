//! 直插方块。变体序号 1 正面朝 +x：货从 -x 邻格的箱子进、往 +x 邻格的箱子出。
//! 过滤、分配每 250 毫秒一件；调节方块每 1,000 毫秒放行一次设定件数。预期值手算。

mod cover_common;

use cover_common::Site;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_factory::{inline_item, InlineWant};
use mw_world::{BlockPos, BlockRegistry};

const DEVICE: BlockPos = BlockPos::new(8, 4, 8);
const SOURCE: BlockPos = BlockPos::new(7, 4, 8);
const EAST: BlockPos = BlockPos::new(9, 4, 8);
const UP: BlockPos = BlockPos::new(8, 5, 8);
const SOUTH: BlockPos = BlockPos::new(8, 4, 9);

fn place(s: &mut Site, at: BlockPos, name: &str, variant: u8) {
    let first = s.reg.lookup(&format!("base:{name}")).unwrap();
    let id = if variant == 0 {
        first
    } else {
        s.reg.variant(first, variant).unwrap()
    };
    s.world.set_block(at, id);
    s.feed();
}

fn open(device: &str, outs: &[BlockPos]) -> Site {
    let mut s = Site::open();
    s.state.industry.inline.bind_blocks(&s.reg);
    for &at in [SOURCE].iter().chain(outs) {
        place(&mut s, at, "chest", 0);
    }
    place(&mut s, DEVICE, device, 1);
    s
}

fn give(s: &mut Site, key: &str, count: u32) {
    let item = s.id(key);
    let chest = s.chests.chest_at(&s.world, SOURCE).unwrap();
    assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
}

fn held(s: &mut Site, at: BlockPos, key: &str) -> u32 {
    let item = s.id(key);
    let chest = s.chests.chest_at(&s.world, at).unwrap();
    let n = chest.read().unwrap().count_of(item);
    n
}

fn set(s: &mut Site, want: InlineWant<'_>) {
    let spec = inline_item(&want);
    assert!(s.state.industry.configurable(DEVICE, &spec), "{spec}");
    s.state.industry.configure(DEVICE, &spec).unwrap();
    s.feed();
}

#[test]
fn a_filter_moves_only_listed_items_from_back_to_front() {
    let mut s = open("inline_filter", &[EAST]);
    set(&mut s, InlineWant::Allow(vec!["copper_ore"]));
    give(&mut s, "coal", 5);
    give(&mut s, "copper_ore", 10);
    s.run(&[50], 1000);
    // 1 秒 4 拍。
    assert_eq!(held(&mut s, EAST, "copper_ore"), 4);
    s.run(&[50], 5000);
    assert_eq!(held(&mut s, EAST, "copper_ore"), 10);
    assert_eq!(held(&mut s, EAST, "coal"), 0);
    assert_eq!(held(&mut s, SOURCE, "coal"), 5);
}

#[test]
fn a_regulator_lets_the_set_count_through_once_a_second() {
    let mut s = open("inline_regulator", &[EAST]);
    set(&mut s, InlineWant::Count("copper_ore", 3));
    give(&mut s, "copper_ore", 20);
    s.run(&[370, 50], 3000);
    assert_eq!(held(&mut s, EAST, "copper_ore"), 9);
}

#[test]
fn a_splitter_deals_shares_in_face_order() {
    // 出口按面序 +x、+y、+z，份额 2、1、1。
    let mut s = open("inline_splitter", &[EAST, UP, SOUTH]);
    set(&mut s, InlineWant::Share(vec![2, 1, 1]));
    give(&mut s, "copper_ore", 9);
    s.run(&[50], 3000);
    let got = [EAST, UP, SOUTH].map(|p| held(&mut s, p, "copper_ore"));
    // 9 件：(2,1,1) 两轮是 4、2、2，剩 1 件给第一个出口。
    assert_eq!(got, [5, 2, 2]);
}

#[test]
fn a_recipe_filter_follows_the_machine_recipe_in_front() {
    let mut s = open("inline_recipe_filter", &[]);
    place(&mut s, EAST, "crusher", 0);
    give(&mut s, "coal", 5);
    give(&mut s, "copper_ore", 5);
    s.run(&[50], 2000);
    assert_eq!(held(&mut s, SOURCE, "copper_ore"), 5, "没有配方时不放行");
    let ore = s.id("copper_ore");
    let recipe = s.state.industry.default_recipe(EAST, "copper_ore").unwrap();
    s.state
        .industry
        .set_machine_recipe(EAST, Some(recipe))
        .unwrap();
    s.run(&[50], 2000);
    assert_eq!(held(&mut s, SOURCE, "copper_ore"), 0);
    assert_eq!(held(&mut s, SOURCE, "coal"), 5);
    let n = s
        .state
        .industry
        .with_machine(EAST, |m| m.input.count(ore))
        .unwrap();
    assert_eq!(n, 5);
}

#[test]
fn inline_settings_survive_a_save_and_go_with_the_block() {
    let mut s = open("inline_filter", &[EAST]);
    set(&mut s, InlineWant::Allow(vec!["coal"]));
    let mut mem = cover_common::Mem::default();
    s.state.industry.save_transit(&mut mem).unwrap();
    let mut back = open("inline_filter", &[EAST]);
    back.state.industry.load_transit(&mut mem).unwrap();
    back.world.drain_events();
    place(&mut back, UP, "chest", 0);
    assert_eq!(back.state.industry.config_of(DEVICE), ["inline:allow:coal"]);
    back.world.set_block(DEVICE, mw_world::AIR);
    back.feed();
    assert!(!back.state.industry.inline.has(DEVICE));
}

#[test]
fn a_rule_picks_the_filtered_items_and_survives_a_save() {
    let mut s = open("inline_filter", &[EAST]);
    // 显示名里带“矿”的放行。
    let spec = mw_mod_factory::rule_item(None, "white;all;name=矿");
    assert!(s.state.industry.configurable(DEVICE, &spec));
    s.state.industry.configure(DEVICE, &spec).unwrap();
    s.feed();
    give(&mut s, "coal", 5);
    give(&mut s, "copper_ore", 3);
    s.run(&[50], 2000);
    assert_eq!(held(&mut s, EAST, "copper_ore"), 3);
    assert_eq!(held(&mut s, EAST, "coal"), 0);
    let mut mem = cover_common::Mem::default();
    s.state.industry.save_transit(&mut mem).unwrap();
    let mut back = open("inline_filter", &[EAST]);
    back.state.industry.load_transit(&mut mem).unwrap();
    back.world.drain_events();
    place(&mut back, UP, "chest", 0);
    assert_eq!(
        back.state.industry.config_of(DEVICE),
        ["inline:allow:", "rule:in:white;all;name=矿"]
    );
    give(&mut back, "coal", 1);
    give(&mut back, "copper_ore", 1);
    back.run(&[50], 2000);
    assert_eq!(held(&mut back, EAST, "copper_ore"), 1);
    assert_eq!(held(&mut back, EAST, "coal"), 0);
}
