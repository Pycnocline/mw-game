#![cfg(feature = "factory")]
//! 传输节点的货在管里行进：到站时间、提速、存档读回、目的地消失，以及画面用的位置。

mod node_fixture;
use mw_logistics::store::ItemStore;
use mw_world::AIR;
use node_fixture::{build, z};

#[test]
fn cargo_walks_the_pipe_and_can_be_seen_on_the_way() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.run(1.5);
    let cargo = fx.ind.pipes().node_cargo(1_500);
    assert_eq!(cargo.len(), 1, "一包在途");
    assert_eq!((cargo[0].node, cargo[0].at), (z(1, 1), z(2, 1)));
    assert_eq!(cargo[0].permille, 500, "走到这格一半");
    assert_eq!(fx.at_dests(dust), [0, 0, 0], "还没到");
    fx.run(0.6);
    assert_eq!(fx.at_dests(dust), [4, 0, 0]);
    assert!(fx.ind.pipes().node_cargo(2_100).is_empty());
}

#[test]
fn boost_kits_also_make_the_cargo_travel_faster() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.ind.pipes.set_node_kits(z(1, 1), 3).unwrap();
    fx.settle();
    fx.run(0.45);
    assert_eq!(
        fx.at_dests(dust),
        [0, 0, 0],
        "250 毫秒抽出，250 毫秒走完，还差一点"
    );
    assert_eq!(fx.ind.pipes().in_transit(), 4);
    fx.run(0.1);
    assert_eq!(fx.at_dests(dust), [4, 0, 0]);
}

#[test]
fn cargo_in_the_pipe_survives_a_save_and_is_delivered_once() {
    let mut a = build();
    let dust = a.id("copper_dust");
    a.give(dust, 4);
    a.run(1.5);
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut b = build();
    b.give(dust, 4);
    let src = b.cont.chest_at(&b.world, z(0, 1)).unwrap();
    src.write().unwrap().take(4, &|_| true);
    b.ind.load_transit(&mut store).unwrap();
    b.settle();
    assert_eq!(b.ind.pipes().in_transit(), 4, "在途货物读回");
    b.run(3.0);
    assert_eq!(b.at_dests(dust).iter().sum::<u32>(), 4);
    assert_eq!(b.count(z(0, 1), dust), 0);
    assert_eq!(b.ind.pipes().in_transit(), 0);
}

#[test]
fn a_destination_removed_mid_flight_sends_the_cargo_back_not_into_thin_air() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.run(1.5);
    fx.world.set_block(z(2, 0), AIR);
    fx.settle();
    fx.run(5.0);
    let total = fx.count(z(3, 0), dust) + fx.count(z(5, 1), dust);
    assert_eq!(
        total + fx.count(z(0, 1), dust) + fx.ind.pipes().in_transit(),
        4
    );
}

#[test]
fn cargo_places_cover_node_and_plain_pipe_cargo_with_neighbours() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.run(1.5);
    let places = fx.ind.pipe_cargo();
    assert_eq!(places.len(), 1);
    let p = places[0];
    assert_eq!(p.cell, [2, 1, 1]);
    assert_eq!(p.from, Some([1, 1, 1]), "第一格从节点来");
    assert_eq!(p.to, Some([2, 1, 0]), "只有一格时往目的地去");
    assert_eq!((p.permille, p.count), (500, 4));
}

#[test]
fn a_node_whose_destinations_are_all_full_is_reported_as_jammed() {
    let mut fx = build();
    let (dust, ore) = (fx.id("copper_dust"), fx.id("copper_ore"));
    for pos in [z(2, 0), z(3, 0), z(5, 1)] {
        let chest = fx.cont.chest_at(&fx.world, pos).unwrap();
        let fill = mw_logistics::Stack {
            item: ore,
            count: 1_000_000,
        };
        while chest.write().unwrap().give(fill) > 0 {}
    }
    fx.run(0.5);
    assert!(fx.ind.pipes().jammed_cells().is_empty(), "没货可抽不算堵");
    fx.give(dust, 4);
    fx.run(3.0);
    assert_eq!(fx.ind.pipes().jammed_cells(), vec![z(1, 1)]);
}
