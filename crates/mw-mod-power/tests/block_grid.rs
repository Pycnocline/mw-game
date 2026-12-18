//! 同一组方块命令跨线程、切段、重启和临时禁用。
use mw_mod_power::{BlockPowerModule, PowerModule, PowerReading, Strategy, BLOCK_POWER_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use mw_world::BlockPos;

fn world(n: usize, off: bool) -> World {
    let mut m = ModuleSet::new();
    m.add(BlockPowerModule)
        .add(PowerModule::new(Strategy::Flow));
    if off {
        m.disable(BLOCK_POWER_ID);
    }
    m.build(WorldConfig {
        threads: n,
        ..Default::default()
    })
    .unwrap()
}

fn submit(w: &mut World, op: u64, body: &str) {
    let cmd = RawCmd {
        player: 1,
        op,
        target: BLOCK_POWER_ID.into(),
        expected_revision: w.snapshot::<PowerReading>().unwrap().0,
        payload: body.as_bytes().to_vec(),
    };
    let receipt = w.submit(cmd.clone()).unwrap();
    assert_eq!(w.submit(cmd).unwrap(), receipt);
}

fn setup(w: &mut World) {
    for (id, s) in [
        "place 0 0 0 base:solar_panel_t1",
        "place 1 0 0 base:cable",
        "place 2 0 0 base:battery",
        "place 3 0 0 base:generator",
        "fuel 3 0 0 base:coal 2",
    ]
    .iter()
    .enumerate()
    {
        submit(w, id as u64 + 1, s);
    }
}

#[test]
fn block_sites_conserve_energy_across_reload_and_rewiring() {
    let mut direct = world(1, false);
    setup(&mut direct);
    direct.advance(141_000).unwrap();
    let battery = BlockPos::new(2, 0, 0);
    let fuel = BlockPos::new(3, 0, 0);
    let read = |w: &World| w.snapshot::<PowerReading>().unwrap().1.clone();
    assert!(read(&direct).energy[&battery] > 0);
    assert_eq!(read(&direct).energy[&fuel], 1_200_000);
    for n in [1, 2, 4, 8] {
        let mut w = world(n, false);
        setup(&mut w);
        w.advance(39_001).unwrap();
        w.advance(71_285).unwrap();
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut disabled = world(n, true);
        disabled.load(&mut store).unwrap();
        assert!(disabled.snapshot::<PowerReading>().is_none());
        disabled.save(&mut store).unwrap();
        let mut resumed = world(n, false);
        resumed.load(&mut store).unwrap();
        assert_eq!(w.digest(), resumed.digest());
        resumed.advance(30_714).unwrap();
        assert_eq!(resumed.digest(), direct.digest());
        assert_eq!(read(&resumed), read(&direct));
        submit(&mut resumed, 6, "remove 1 0 0");
        resumed.advance(10_000).unwrap();
        assert_eq!(
            read(&resumed).energy[&battery],
            read(&direct).energy[&battery]
        );
    }
}

#[test]
fn failed_edit_is_atomic() {
    let mut w = world(1, false);
    w.advance(501).unwrap();
    let before = w.digest();
    let bad = RawCmd {
        target: BLOCK_POWER_ID.into(),
        player: 1,
        op: 1,
        expected_revision: 0,
        payload: b"place 0 0 0 base:unknown".to_vec(),
    };
    assert!(w.submit(bad).is_err());
    assert_eq!(w.digest(), before);
}

#[test]
fn equal_priority_reloads_in_installation_order_not_coordinate_order() {
    let mut w = world(1, false);
    for (op, body) in [
        "place 0 0 0 base:solar_panel_t1",
        "place 1 0 0 base:cable",
        "place 2 0 0 base:battery",
        "place 1 0 1 base:battery",
    ]
    .into_iter()
    .enumerate()
    {
        submit(&mut w, op as u64 + 1, body);
    }
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut copy = world(4, false);
    copy.load(&mut store).unwrap();
    w.advance(141000).unwrap();
    copy.advance(141000).unwrap();
    let expected = w.snapshot::<PowerReading>().unwrap().1;
    assert!(expected.energy[&BlockPos::new(2, 0, 0)] > 0);
    assert_eq!(expected, copy.snapshot::<PowerReading>().unwrap().1);
    assert_eq!(w.digest(), copy.digest());
}
