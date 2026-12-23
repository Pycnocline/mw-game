//! 大型发电设备的部件：少一件就停机并说清缺哪件、装在哪；拆一件只掉它自己；装回去接着干。

mod grand_kit;

use grand_kit::{at, Site, GRAND, INLETS, OUTLETS, POOL, STEAM, WATER};
use mw_mod_powerplant::{Gauge, PlantPart, PlantStatus, Stall};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

/// 整机机组中间那个低压缸的部件格：控制器朝西，沿机组第 30 格、缸顶。
const LP: BlockPos = BlockPos::new(-35, 24, 8);
/// 控制棒驱动机构，在池沿上。
const ROD_DRIVE: BlockPos = BlockPos::new(5, 20, 1);

fn status(s: &Site, pos: BlockPos) -> PlantStatus {
    s.state.powerplants.status(pos).unwrap()
}

fn missing(part: PlantPart) -> PlantStatus {
    PlantStatus::Idle(Some(Stall::MissingPart(part)))
}

fn set(s: &mut Site, pos: BlockPos, name: Option<&str>) {
    match name {
        Some(name) => s.put(pos, name),
        None => {
            s.world.set_block(pos, AIR);
        }
    }
    s.flush();
}

#[test]
fn a_missing_cylinder_stops_the_turbine_until_it_is_back() {
    let mut s = Site::open();
    s.grand(&INLETS, &OUTLETS);
    s.wake(1);
    let name = PlantPart::TurbineLp.block().strip_prefix("base:").unwrap();
    assert_eq!(
        s.reg.lookup(PlantPart::TurbineLp.block()),
        s.world.block(LP)
    );
    set(&mut s, LP, None);
    for d in INLETS {
        s.fill(d, "steam", 8_000);
    }
    s.run(100, 1_000);
    // 机组还认得出来，汽一口没用，电一点没发。
    assert_eq!((s.buffered(), s.tanks(&INLETS)), (0, 32_000));
    assert_eq!(status(&s, GRAND), missing(PlantPart::TurbineLp));
    let window = s.state.machine_window(GRAND, 0).unwrap();
    assert_eq!(window.reason, 27);
    assert_eq!(window.reason_item, format!("base:{name}@-35 24 8"));
    // 换成外壳也一样算缺。
    set(&mut s, LP, Some("shell_t6"));
    assert_eq!(status(&s, GRAND), missing(PlantPart::TurbineLp));

    set(&mut s, LP, Some(name));
    let view = s.state.part_view(&s.world, LP).unwrap();
    assert_eq!(view.part, PlantPart::TurbineLp);
    s.run(100, 1_000);
    assert_eq!(s.buffered(), 14_400_000);
    assert_eq!(status(&s, GRAND), PlantStatus::Running);
}

#[test]
fn taking_a_part_off_the_pool_keeps_the_fuel_in_it() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.rods(64 * 9);
    for d in WATER {
        s.fill(d, "water", 14_000);
    }
    s.run(100, 1_000);
    let made = s.tanks(&STEAM);
    assert!(made > 0);
    set(&mut s, ROD_DRIVE, None);
    s.run(100, 5_000);
    assert_eq!(s.tanks(&STEAM), made, "缺件时不烧水");
    assert_eq!(status(&s, POOL), missing(PlantPart::RodDrive));

    let name = PlantPart::RodDrive.block().strip_prefix("base:").unwrap();
    set(&mut s, ROD_DRIVE, Some(name));
    s.run(100, 1_000);
    assert!(s.tanks(&STEAM) > made, "燃料还在堆里，接着烧");
    let view = s.state.part_view(&s.world, ROD_DRIVE).unwrap();
    assert_eq!(view.status, Some(PlantStatus::Running));
    assert!(view
        .gauges
        .iter()
        .any(|&(g, n)| g == Gauge::SteamMade && n > 0));
}

#[test]
fn a_part_outside_any_unit_says_so() {
    let mut s = Site::open();
    let name = PlantPart::Refueler.block().strip_prefix("base:").unwrap();
    set(&mut s, at([0, 0, 0]), Some(name));
    let view = s.state.part_view(&s.world, at([0, 0, 0])).unwrap();
    assert_eq!((view.status, view.gauges.len()), (None, 0));
}
