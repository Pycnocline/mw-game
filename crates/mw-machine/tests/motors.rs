//! 载具用电：电动机按需取电、分不足时按比例出力，充电口对上才通电且不收维持费，两样都随存档走。

mod busbar_rig;
use busbar_rig::*;
use mw_machine::{BusBlock, MotorsSave, RemoteLinksSave};
use mw_save::Persist;
use mw_world::{BlockId, AIR};

const DOCK: BlockId = BlockId(8);
/// 电动机不登记成设备，方块是什么都行。
const MOTOR: i32 = 11;

/// 发电机和车隔着一格，各有一个充电口。
fn site() -> Site {
    let mut site = Site::new(1, 100);
    site.factory.register_bus_block(DOCK, BusBlock::Dock);
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    site.put(at(2), DOCK);
    site.put(at(4), DOCK);
    for x in 5..MOTOR {
        site.put(at(x), CABLE);
    }
    site.supply(at(0), 100);
    site
}

fn step(site: &mut Site, to: u64) -> (u32, u64) {
    site.factory.link_motors();
    site.run(to);
    let out = site.factory.plant.flows().source_out.first();
    (
        site.factory.motor_share(at(MOTOR)),
        out.copied().unwrap_or(0),
    )
}

#[test]
fn a_motor_draws_through_docked_ports_without_upkeep() {
    let mut site = site();
    site.factory.set_motor(at(MOTOR), 30);
    assert_eq!(step(&mut site, 1_000).0, 0, "还没对上");
    site.factory.switch_docks(&[], &[(at(2), at(4))]);
    assert_eq!(step(&mut site, 2_000), (1000, 30), "正好是电动机要的");
    site.factory.set_motor(at(MOTOR), 12);
    assert_eq!(step(&mut site, 3_000), (1000, 12));
    site.factory.switch_docks(&[at(2)], &[]);
    assert_eq!(step(&mut site, 4_000).0, 0, "分开就断电");
    site.factory.set_motor(at(MOTOR), 0);
    assert!(site.factory.motors().is_empty());
}

#[test]
fn a_short_supply_gives_part_of_the_power() {
    let mut site = site();
    site.factory.switch_docks(&[], &[(at(2), at(4))]);
    site.supply(at(0), 10);
    site.factory.set_motor(at(MOTOR), 40);
    let (share, _) = step(&mut site, 1_000);
    // 40 拆成十份、每份 4，电网只按整份给：10 够两份。
    assert_eq!(share, 200);
    // 旁边的电缆没了，就分不到。
    site.put(at(MOTOR - 1), AIR);
    assert_eq!(step(&mut site, 2_000).0, 0);
}

#[test]
fn removing_a_port_ends_the_pair() {
    let mut site = site();
    site.factory.switch_docks(&[], &[(at(2), at(4))]);
    assert_eq!(site.factory.cables.dock_pairs(), [(at(2), at(4))]);
    site.put(at(4), AIR);
    assert!(site.factory.cables.dock_pairs().is_empty());
}

#[test]
fn motors_and_docked_ports_survive_a_save() {
    let mut old = site();
    old.factory.switch_docks(&[], &[(at(2), at(4))]);
    old.factory.set_motor(at(MOTOR), 30);
    step(&mut old, 1_000);
    let factory = &mut old.factory;
    let motors = MotorsSave { factory }.save_state();
    let factory = &mut old.factory;
    let links = RemoteLinksSave { factory }.save_state();

    let mut new = site();
    let factory = &mut new.factory;
    MotorsSave { factory }.load_state(&motors).unwrap();
    assert_eq!(new.factory.motor_share(at(MOTOR)), 1000, "读档就有力");
    let factory = &mut new.factory;
    RemoteLinksSave { factory }.load_state(&links).unwrap();
    assert_eq!(step(&mut new, 1_000), (1000, 30));
    let factory = &mut new.factory;
    let cut = &motors[..motors.len() - 1];
    assert!(MotorsSave { factory }.load_state(cut).is_err());
}
