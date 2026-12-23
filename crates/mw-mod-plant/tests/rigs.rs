//! 组件拼成的设备：缺配套不开工并说清缺哪样，一台配套带四个工位，拆掉一块只影响它自己。

mod plant_kit;

use mw_mod_plant::{Catalog, Module, Part, PlantSite, Stall};
use mw_world::{BlockId, WorldEvent, AIR};
use plant_kit::*;

const CONTROL: BlockId = BlockId(20);
const CABINET: BlockId = BlockId(21);

/// 和 [`built`] 同样的厂房，设备改成要挨着控制柜和配电柜的工位。
fn site() -> (Grid, PlantSite) {
    built_with(parts())
}

fn parts() -> Catalog {
    let mut catalog = catalog();
    catalog.devices[0].modules = vec![Module::Control, Module::Power];
    catalog.parts.insert(CONTROL, Part::Module(Module::Control));
    catalog.parts.insert(CABINET, Part::Module(Module::Power));
    catalog
}

fn drive(world: &Grid, site: &mut PlantSite, ms: u64) {
    let mut io = Io {
        stock: 1_000,
        ..Io::default()
    };
    for _ in 0..ms / 50 {
        site.recheck(world);
        site.run(50, |_| 100, &mut io);
    }
}

#[test]
fn a_station_waits_for_its_cabinets_and_says_which() {
    let (mut world, mut site) = site();
    drive(&world, &mut site, 130_000);
    let view = site.view(TERM).unwrap();
    assert_eq!(
        (view.devices, view.stall),
        (0, Some(Stall::Module(Module::Control)))
    );
    let station = p(2, 0, 1);
    let lacking = |site: &PlantSite| site.piece_view(station).unwrap().lacking;
    assert_eq!(lacking(&site), [Module::Control, Module::Power].into());

    world.set(&mut site, p(1, 0, 1), CONTROL);
    drive(&world, &mut site, 20_000);
    assert_eq!(lacking(&site), [Module::Power].into());
    // 只碰到角不算挨着。
    world.set(&mut site, p(3, 1, 1), CABINET);
    drive(&world, &mut site, 20_000);
    assert_eq!(site.view(TERM).unwrap().devices, 0);

    world.set(&mut site, p(2, 1, 1), CABINET);
    drive(&world, &mut site, 20_000);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.devices, view.stall), (1, None), "{view:?}");
    let control = site.piece_view(p(1, 0, 1)).unwrap();
    assert!(control.running);
    assert_eq!((control.stations, control.busy, control.demand), (1, 1, 2));

    // 拆掉配电柜只停工位，别的件都还在。
    world.set(&mut site, p(2, 1, 1), AIR);
    world.set(&mut site, p(3, 1, 1), AIR);
    drive(&world, &mut site, 20_000);
    assert_eq!(site.view(TERM).unwrap().devices, 0);
    assert_eq!(site.piece_view(p(1, 0, 1)).unwrap().stations, 1);
}

/// 一台控制柜和一台配电柜带四个工位；第五个停着，再补一套才开。
#[test]
fn one_set_of_cabinets_feeds_four_stations() {
    let (mut world, mut site) = site();
    world.set(&mut site, p(2, 0, 3), AIR);
    for z in 0..5 {
        world.set(&mut site, p(2, 0, z), TOOL);
    }
    world.set(&mut site, p(3, 0, 0), CONTROL);
    world.set(&mut site, p(3, 0, 1), CABINET);
    drive(&world, &mut site, 130_000);
    assert_eq!(site.view(TERM).unwrap().devices, 4);
    let last = site.piece_view(p(2, 0, 4)).unwrap();
    assert_eq!(last.lacking, [Module::Control, Module::Power].into());
    world.set(&mut site, p(3, 0, 2), CONTROL);
    world.set(&mut site, p(3, 0, 3), CABINET);
    drive(&world, &mut site, 20_000);
    assert_eq!(site.view(TERM).unwrap().devices, 5);
}

/// 不用配套的整机挨着柜子也不算进那一组。
#[test]
fn whole_machines_stay_out_of_the_group() {
    let (mut world, mut site) = {
        let mut catalog = catalog();
        catalog.parts.insert(CONTROL, Part::Module(Module::Control));
        built_with(catalog)
    };
    world.set(&mut site, p(1, 0, 1), CONTROL);
    drive(&world, &mut site, 130_000);
    assert!(site.view(TERM).unwrap().devices > 0);
    let control = site.piece_view(p(1, 0, 1)).unwrap();
    assert_eq!((control.stations, control.running), (0, false));
    assert_eq!(site.piece_view(p(2, 0, 1)).unwrap().stations, 1);
}

/// 关掉控制柜：工位停下，投进去的料退回厂里，读档后还是关着；再打开就接着做。
#[test]
fn a_switched_off_cabinet_stops_its_stations_and_stays_off_after_loading() {
    let (mut world, mut site) = site();
    let control = p(1, 0, 1);
    world.set(&mut site, control, CONTROL);
    world.set(&mut site, p(2, 1, 1), CABINET);
    drive(&world, &mut site, 130_000);
    assert_eq!(site.view(TERM).unwrap().devices, 1);
    assert_eq!(site.switch(control), Some(true));
    assert_eq!(site.switch(p(2, 1, 1)), None, "只有控制柜有开关");

    assert!(site.set_switch(control, false));
    drive(&world, &mut site, 5_000);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.devices, view.stall), (0, Some(Stall::SwitchedOff)));
    let piece = site.piece_view(control).unwrap();
    assert_eq!((piece.on, piece.off, piece.busy), (Some(false), 1, 0));

    let bytes = site.save();
    let mut again = PlantSite::new(parts());
    again.load(&bytes).unwrap();
    let event = WorldEvent::BlockChanged {
        pos: TERM,
        old: AIR,
        new: TERMINAL,
    };
    again.on_events(&world, &[event]);
    drive(&world, &mut again, 20_000);
    assert_eq!(again.switch(control), Some(false));
    assert_eq!(again.view(TERM).unwrap().devices, 0);

    assert!(again.set_switch(control, true));
    drive(&world, &mut again, 5_000);
    assert_eq!(again.view(TERM).unwrap().devices, 1);
    assert!(!again.set_switch(p(2, 0, 1), false), "工位没有开关");
}
