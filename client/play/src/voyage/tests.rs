//! 起航与返航的宿主走查：缺部件、缺燃料、往返两次。

use crate::game::VoxelGame;
use crate::{default_items, Mode, Survival};
use mw_items::{ItemStack, PlayerInv};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_voyage::capsule::{self, Ship, BEACON, CONSOLE};
use mw_voyage::structures::{drill_layout, port_layout, CARGO_CONSOLE};
use mw_world::{BlockPos, BlockRegistry};

/// 帧推进到落点和区块都定下来。时间不走。
fn settle(game: &mut VoxelGame) {
    for _ in 0..30_000 {
        game.frame(&FrameInput::default(), 0.0);
        if !game.arriving() && !game.teleporting() && game.stream_is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("没有落定：{:?}", game.player().body.pos);
}

fn put(game: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = game.registry().lookup(name).unwrap();
    game.set_block(at, id).unwrap();
}

fn feet(game: &VoxelGame) -> BlockPos {
    let p = game.player().body.pos;
    BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

#[test]
fn a_built_capsule_flies_there_and_back_and_returns_to_its_beacon() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let coke = items.id("coke").unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = VoxelGame::new(2026, cfg).unwrap();
    settle(&mut game);
    let at = feet(&game).offset([4, 1, 0]);
    let ship = Ship::of_console(CONSOLE).unwrap();

    put(&mut game, at, CONSOLE);
    let lacking = game.launch(ship, at, &mut s).unwrap_err();
    assert!(lacking.contains('×'), "{lacking}");
    for (o, name) in capsule::layout() {
        put(&mut game, at.offset(o), name);
    }
    assert!(game.launch(ship, at, &mut s).is_err(), "没带燃料");
    s.inv.inv.set(0, Some(ItemStack::new(coke, 64)));
    s.inv.inv.set(1, Some(ItemStack::new(coke, 64)));
    s.inv.inv.set(2, Some(ItemStack::new(coke, 64)));

    game.launch(ship, at, &mut s).unwrap();
    assert_eq!(s.inv.inv.count(coke), 192 - 80, "往返 160 单位，焦炭每个 2");
    assert_eq!(game.active_dimension().as_str(), ship.dimension);
    settle(&mut game);
    let mut notes = Vec::new();
    game.place_due_beacon(&mut notes);
    let [x, y, z] = game.dim.voyage.site.expect("放下了返航信标");
    let beacon = BlockPos::new(x, y, z);
    assert_eq!(
        game.block(beacon),
        game.registry().lookup(BEACON),
        "{beacon:?}"
    );

    game.fly_home().unwrap();
    settle(&mut game);
    assert!(game.active_dimension().is_main());
    let home = feet(&game);
    assert!(
        (home.x - at.x).abs() <= 4 && (home.z - at.z).abs() <= 4,
        "{home:?}"
    );

    game.launch(ship, at, &mut s).unwrap();
    settle(&mut game);
    let again = feet(&game);
    assert!(
        (again.x - beacon.x).abs() <= 2 && (again.z - beacon.z).abs() <= 2,
        "落回信标旁：{again:?} {beacon:?}"
    );
    assert!(game.fly_home().is_ok());
    assert_eq!(s.inv.inv.count(coke), 192 - 160, "第二次又付了一趟往返");
}

/// 在外域搭发射台和一座钻机，回家后照常发货，矿进控制台旁的箱子。
#[test]
fn an_outpost_keeps_shipping_after_the_player_leaves() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let id = |k: &str| items.id(k).unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let mut game = VoxelGame::new(2026, cfg).unwrap();
    settle(&mut game);
    let at = feet(&game).offset([4, 1, 0]);
    put(&mut game, at, CONSOLE);
    for (o, name) in capsule::layout() {
        put(&mut game, at.offset(o), name);
    }
    let chest_at = at.offset([1, 0, 0]);
    put(&mut game, chest_at, "base:chest");
    let chest = game.chest_at(chest_at).expect("开箱");
    let coke = ItemStack::new(id("coke"), 64);
    for slot in 0..2 {
        chest.write().unwrap().set_slot(slot, Some(coke));
    }

    let ship = Ship::of_console(CONSOLE).unwrap();
    game.launch(ship, at, &mut s).unwrap();
    settle(&mut game);
    let base = feet(&game).offset([6, 2, 0]);
    assert!(game.open_port(base).is_err(), "还没搭");
    put(&mut game, base, CARGO_CONSOLE);
    for (o, name) in port_layout() {
        put(&mut game, base.offset(o), name);
    }
    assert!(game.open_port(base).is_err(), "没有钻机");
    let outcrop = base.offset([5, 0, 0]);
    put(&mut game, outcrop, "base:outcrop_tungsten");
    for (o, name) in drill_layout() {
        put(&mut game, outcrop.offset(o), name);
    }
    let note = game.open_port(base).unwrap();
    assert!(note.contains('1'), "{note}");

    game.fly_home().unwrap();
    settle(&mut game);
    let mut notes = Vec::new();
    // 第 600 秒发 300 份，第 720 秒到。
    for _ in 0..25 {
        notes.extend(game.frame(&FrameInput::default(), 30.0).notices);
    }
    let ore = id("ore_tungsten");
    assert_eq!(chest.read().unwrap().count_of(ore.0), 300, "{notes:?}");
    assert_eq!(
        chest.read().unwrap().count_of(id("coke").0),
        128 - 70,
        "一舱 140 份燃料"
    );
}
