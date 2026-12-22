//! 从放下终端到出货的整条路径；预期值按条件表手算。

mod plant_kit;

use mw_mod_plant::{PlantSite, Stall};
use mw_plant_line::Res;
use mw_world::{WorldEvent, AIR};
use plant_kit::*;

#[test]
fn fills_up_then_produces_and_reacts_to_doors_and_holes() {
    let (mut world, mut site) = built();
    let mut io = Io::default();
    run(&world, &mut site, &mut io, 50);
    let view = site.view(TERM).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!((view.devices, view.demand, view.required), (2, 5, 90));
    assert_eq!(site.power_ports(TERM), [p(-1, 0, 4)]);

    // 内部格属于这间厂房，外壳和外面不算。
    assert_eq!(site.hall_at(TERM), Some(TERM));
    assert_eq!(site.hall_at(p(5, 0, 2)), None);
    assert_eq!(view.stall, Some(Stall::Dirty));

    io.stock = 2;
    run(&world, &mut site, &mut io, 89_000);
    assert_eq!((site.view(TERM).unwrap().busy, io.got.len()), (0, 0));
    run(&world, &mut site, &mut io, 9_000);
    // 90% 开工，每批 6 片，两批；做完再装车送到出料口。
    assert_eq!(io.got.get(&Res::Item(20)), Some(&12));
    // 料用完了，停在缺料上。
    let stall = site.view(TERM).unwrap().stall;
    assert!(matches!(stall, Some(Stall::Input(_))), "{stall:?}");

    world.set(&mut site, p(5, 0, 2), DOOR_OPEN);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.cleanliness, view.open_doors), (70, 1));
    assert_eq!(view.stall, Some(Stall::DoorOpen));
    world.set(&mut site, p(5, 0, 2), DOOR_SHUT);
    assert!(!site.view(TERM).unwrap().checking);

    world.set(&mut site, p(5, 1, 1), AIR);
    run(&world, &mut site, &mut io, 50);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.cleanliness), (false, 0));
    assert_eq!(view.gaps, [p(5, 1, 1)]);
    assert_eq!(view.stall, Some(Stall::Open));
    assert_eq!(site.hall_at(TERM), None);
}

#[test]
fn save_and_load_continue_without_rescanning() {
    let (world, mut site) = built();
    let mut io = Io {
        stock: 6,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 97_000);
    assert!(site.view(TERM).unwrap().busy > 0);
    let bytes = site.save();

    let mut loaded = PlantSite::new(catalog());
    loaded.load(&bytes).unwrap();
    let event = WorldEvent::BlockChanged {
        pos: TERM,
        old: AIR,
        new: TERMINAL,
    };
    loaded.on_events(&world, &[event]);
    let view = loaded.view(TERM).unwrap();
    assert!(view.formed && !view.checking);
    assert_eq!(view.busy, site.view(TERM).unwrap().busy);
    assert_eq!(loaded.save(), bytes);

    let mut other = Io::default();
    run(&world, &mut site, &mut io, 20_000);
    run(&world, &mut loaded, &mut other, 20_000);
    assert_eq!(loaded.save(), site.save());
    assert!(loaded.load(&[0]).is_err());
}

#[test]
fn removing_the_terminal_returns_the_stock() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 9,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 92_000);
    let old = world.0.insert(TERM, AIR).unwrap();
    let event = WorldEvent::BlockChanged {
        pos: TERM,
        old,
        new: AIR,
    };
    let gone = site.on_events(&world, &[event]);
    let back: u64 = gone[0].1.get(&Res::Item(10)).copied().unwrap_or(0);
    let made = io.got.get(&Res::Item(20)).copied().unwrap_or(0)
        + gone[0].1.get(&Res::Item(20)).copied().unwrap_or(0);
    // 90% 起每批 6 片。
    assert_eq!(back + made / 6, 9);
    assert_eq!(site.view(TERM), None);
}

/// 炼钢的设备摆进洁净厂房不算数，换回本厂的设备才开工。
#[test]
fn a_device_from_another_kind_of_hall_does_not_count() {
    let (mut world, mut site) = built();
    for z in [1, 3] {
        world.set(&mut site, p(2, 0, z), FOREIGN);
    }
    let mut io = Io {
        stock: 100,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 120_000);
    assert_eq!((io.stock, io.got.len()), (100, 0));
    world.set(&mut site, p(2, 0, 1), TOOL);
    run(&world, &mut site, &mut io, 20_000);
    assert!(io.got.values().sum::<u64>() > 0);
}
