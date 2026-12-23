//! 物品直链与分叉管网卸载回归测试（#2315）。

mod unload_rig;

use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_world::AIR;
use unload_rig::*;

fn chest_count(c: &Shared<Chest>, item: u32) -> u32 {
    c.read()
        .unwrap()
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| s.count)
        .sum()
}

#[test]
fn item_pipe_keeps_moving_when_unloaded_or_partially_reloaded() {
    let mut r = Rig::new(&[C0, C1]);
    let dust = r.ind.items().id("copper_dust").unwrap().0;
    r.place(at(13, 1), "base:chest");
    for x in 14..=17 {
        r.place(at(x, 1), "base:pipe_t0");
    }
    r.place(at(18, 1), "base:chest");
    r.settle();
    let src = r.cont.chest_at(&r.world, at(13, 1)).unwrap();
    let dst = r.cont.chest_at(&r.world, at(18, 1)).unwrap();
    ItemStore::give(
        &mut *src.write().unwrap(),
        Stack {
            item: dust,
            count: 8,
        },
    );
    assert_eq!(r.ind.pipes().run_count(), 1);
    let c0 = r.world.remove_chunk(C0).unwrap();
    r.world.remove_chunk(C1).unwrap();
    r.settle();
    r.world.insert_chunk(C0, c0);
    r.settle();
    r.world.remove_chunk(C0).unwrap();
    r.settle();
    r.poke_far_chunk();
    assert_eq!(r.ind.pipes().run_count(), 1);
    r.run(30, 100);
    assert_eq!(chest_count(&dst, dust), 8);
    assert_eq!(r.ind.pipes().in_transit(), 0);
}

#[test]
fn item_pipe_break_on_loaded_half_retires_and_conserves_items() {
    let mut r = Rig::new(&[C0, C1]);
    let dust = r.ind.items().id("copper_dust").unwrap().0;
    r.place(at(13, 1), "base:chest");
    for x in 14..=17 {
        r.place(at(x, 1), "base:pipe_t0");
    }
    r.place(at(18, 1), "base:chest");
    r.settle();
    let src = r.cont.chest_at(&r.world, at(13, 1)).unwrap();
    let dst = r.cont.chest_at(&r.world, at(18, 1)).unwrap();
    ItemStore::give(
        &mut *src.write().unwrap(),
        Stack {
            item: dust,
            count: 8,
        },
    );
    r.run(2, 100);
    r.world.remove_chunk(C1).unwrap();
    r.settle();
    assert_eq!(r.ind.pipes().run_count(), 1);
    r.world.set_block(at(14, 1), AIR);
    let (dropped, _) = r.settle();
    assert_eq!(r.ind.pipes().run_count(), 0);
    assert_eq!(r.ind.pipes().in_transit(), 0);
    assert_eq!(
        chest_count(&src, dust) + chest_count(&dst, dust) + dropped,
        8
    );
}

#[test]
fn branching_item_tree_keeps_moving_when_partially_reloaded() {
    let mut r = Rig::new(&[C0, C1]);
    let dust = r.ind.items().id("copper_dust").unwrap().0;
    r.place(at(13, 1), "base:chest");
    for x in 14..=17 {
        r.place(at(x, 1), "base:pipe_t0");
    }
    r.place(at(15, 2), "base:pipe_t0");
    r.place(at(15, 3), "base:chest");
    r.place(at(18, 1), "base:chest");
    r.settle();
    let src = r.cont.chest_at(&r.world, at(13, 1)).unwrap();
    let d1 = r.cont.chest_at(&r.world, at(15, 3)).unwrap();
    let d2 = r.cont.chest_at(&r.world, at(18, 1)).unwrap();
    ItemStore::give(
        &mut *src.write().unwrap(),
        Stack {
            item: dust,
            count: 8,
        },
    );
    assert_eq!(r.ind.pipes().tree_count(), 1);
    let c0 = r.world.remove_chunk(C0).unwrap();
    r.world.remove_chunk(C1).unwrap();
    r.settle();
    r.world.insert_chunk(C0, c0);
    r.settle();
    r.world.remove_chunk(C0).unwrap();
    r.settle();
    r.poke_far_chunk();
    assert_eq!(r.ind.pipes().tree_count(), 1);
    r.run(30, 100);
    assert_eq!(chest_count(&d1, dust) + chest_count(&d2, dust), 8);
    assert_eq!(r.ind.pipes().in_transit(), 0);
}
