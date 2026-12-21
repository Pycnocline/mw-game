//! 报警灯挨着带信号件的容器：有信号换发光方块，信号没了换回来。

mod cover_common;

use cover_common::*;
use mw_logistics::store::ItemStore;
use mw_mod_factory::CoverWant;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn an_alarm_lamp_lights_while_a_neighbour_signals() {
    let mut s = Site::open();
    let lamp = BlockPos::new(4, 4, 8);
    let off = s.reg.lookup("base:alarm_lamp").unwrap();
    s.world.set_block(lamp, off);
    s.feed();
    assert!(s.state.take_block_edits(&s.world).is_empty());
    let cover = mw_mod_factory::cover_item(2, Some(&CoverWant::Signal("stock")));
    s.state.industry.configure(CHEST, &cover).unwrap();
    s.feed();
    let ore = s.id("copper_ore");
    let chest = s.chests.chest_at(&s.world, CHEST).unwrap();
    // 864 / 1728 装满一半，强度 7。
    let stack = mw_logistics::Stack {
        item: ore,
        count: 864,
    };
    assert_eq!(chest.write().unwrap().give(stack), 864);
    s.run(&[50], 500);
    let lit = s.reg.lookup("base:alarm_lamp_lit");
    let edits = s.state.take_block_edits(&s.world);
    assert_eq!(edits, vec![(lamp, lit.unwrap())]);
    // 清空箱子，下一拍信号归零，报警灯换回本名。
    s.world.set_block(lamp, lit.unwrap());
    s.feed();
    while chest.write().unwrap().take_any(64).is_some() {}
    s.run(&[50], 500);
    assert_eq!(s.state.take_block_edits(&s.world), vec![(lamp, off)]);
}

/// 单机入口 `on_events_with_chests` 也要认得新放下的报警灯。
#[test]
fn an_alarm_lamp_is_tracked_by_the_single_player_entry() {
    let mut s = Site::open();
    let lamp = BlockPos::new(4, 4, 8);
    s.world
        .set_block(lamp, s.reg.lookup("base:alarm_lamp").unwrap());
    let events = s.world.drain_events();
    let lost = s
        .state
        .on_events_with_chests(&s.world, &events, &events, &mut s.chests);
    assert!(lost.is_empty());
    let cover = mw_mod_factory::cover_item(2, Some(&CoverWant::Signal("stock")));
    s.state.industry.configure(CHEST, &cover).unwrap();
    s.feed();
    let item = s.id("copper_ore");
    let chest = s.chests.chest_at(&s.world, CHEST).unwrap();
    let stack = mw_logistics::Stack { item, count: 864 };
    assert_eq!(chest.write().unwrap().give(stack), 864);
    s.run(&[50], 500);
    let lit = s.reg.lookup("base:alarm_lamp_lit").unwrap();
    assert_eq!(s.state.take_block_edits(&s.world), vec![(lamp, lit)]);
}
