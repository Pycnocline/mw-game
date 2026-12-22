//! 放下终端，按图纸把整座厂房搭起来：创造模式直接铺，生存模式飞行机从工程仓运料。

#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, megabuild::MegaNotice, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

const PRINT: &str = "steel_hall";

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 半空中放好终端的世界。
fn open() -> (VoxelGame, BlockPos) {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 3,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 300);
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    let at = BlockPos::new(x + 2, y + 24, z);
    let id = g.registry().lookup("base:plant_terminal_steel").unwrap();
    g.set_block(at, id).unwrap();
    settle(&mut g, 10);
    (g, at)
}

fn formed(g: &mut VoxelGame, at: BlockPos) -> bool {
    settle(g, 200);
    let page = g.site_page_at(at).unwrap();
    // 图纸按钮只在厂房没成形或没有设备时出现。
    page.actions.is_empty()
}

#[test]
fn a_terminal_offers_its_prints_and_creative_mode_lays_one_out() {
    let (mut g, at) = open();
    let page = g.site_page_at(at).unwrap();
    let keys: Vec<_> = page.actions.iter().map(|a| a.key.as_ref()).collect();
    assert_eq!(keys, ["print_steel_hall", "print_works_hall"]);
    let cells = g.hall_raise(at, PRINT, 1, None).unwrap();
    assert!(cells > 1_000, "{cells}");
    let done = (0..200).any(|_| g.megabuild_tick() == Some(MegaNotice::Finished));
    assert!(done, "剩 {} 格", g.megabuild_remaining());
    assert!(formed(&mut g, at), "{:?}", g.site_page_at(at));
    assert_eq!(g.hall_plan(at, PRINT, 1).unwrap().gaps().count(), 0);
}

#[test]
fn a_chest_in_the_way_stops_the_job_before_it_starts() {
    let (mut g, at) = open();
    let plan = g.hall_plan(at, PRINT, 0).unwrap();
    let (corner, _) = plan.gaps().next().unwrap();
    let chest = g.registry().lookup("base:chest").unwrap();
    g.set_block(corner, chest).unwrap();
    assert_eq!(g.hall_raise(at, PRINT, 0, None), Err(1));
    assert_eq!(g.megabuild_remaining(), 0);
}

#[test]
fn drones_raise_the_hall_from_what_the_depot_holds() {
    let (mut g, at) = open();
    let depot = at.offset([0, 0, -5]);
    let block = g.registry().lookup(mw_crew::DEPOT_BLOCK).unwrap();
    g.set_block(depot, block).unwrap();
    let mut need: BTreeMap<_, u32> = BTreeMap::new();
    for (_, block) in g.hall_plan(at, PRINT, 0).unwrap().gaps() {
        let item = g.bindings().item_of(block);
        *need.entry(item.expect("图上的方块都要有物品")).or_default() += 1;
    }
    // 工程仓装不下整座厂房，旁边再放两只箱子，飞行机一样会去取。
    let spot = g.registry().lookup("base:chest").unwrap();
    let stores = [depot, depot.offset([-2, 0, 0]), depot.offset([-4, 0, 0])];
    for at in &stores[1..] {
        g.set_block(*at, spot).unwrap();
    }
    let stores = stores.map(|at| g.chest_at(at).unwrap());
    let (items, _) = default_items().unwrap();
    for (&item, &n) in &need {
        let mut left = n;
        for store in &stores {
            left -= store.write().unwrap().give(ItemStack::new(item, left));
        }
        assert_eq!(left, 0, "箱子不够装");
    }
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let from = [depot.x, depot.y, depot.z];
    let cells = g.hall_raise(at, PRINT, 0, Some(from)).unwrap();
    assert_eq!(cells as u32, need.values().sum::<u32>());
    let done = (0..6_000).any(|_| {
        g.crew_tick(100, &mut s);
        g.megabuild_tick() == Some(MegaNotice::Finished)
    });
    assert!(
        done,
        "剩 {} 格，缺 {:?}",
        g.megabuild_remaining(),
        g.megabuild_missing()
    );
    let empty =
        |s: &Arc<RwLock<mw_play::Chest>>| s.read().unwrap().slots().iter().all(Option::is_none);
    assert!(stores.iter().all(empty), "料应当正好用完");
    assert!(formed(&mut g, at), "{:?}", g.site_page_at(at));
}
