//! 组件拼成的设备：缺配套不开工并说清缺哪样，一台配套带四个工位，拆掉一块只影响它自己。

mod plant_kit;

use mw_mod_plant::{Module, Part, PlantSite, Stall};
use mw_world::{BlockId, AIR};
use plant_kit::*;

const CONTROL: BlockId = BlockId(20);
const CABINET: BlockId = BlockId(21);

/// 和 [`built`] 同样的厂房，设备改成要挨着控制柜和配电柜的工位。
fn site() -> (Grid, PlantSite) {
    let mut catalog = catalog();
    catalog.devices[0].modules = vec![Module::Control, Module::Power];
    catalog.parts.insert(CONTROL, Part::Module(Module::Control));
    catalog.parts.insert(CABINET, Part::Module(Module::Power));
    built_with(catalog)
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
