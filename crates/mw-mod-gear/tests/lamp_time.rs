//! 时钟只能在合法命令和推进时入账，开关前的零头按旧状态结算。
use mw_mod_gear::{GearModule, GearSystem, GEAR_ID};
use mw_runtime::{ModuleSet, System, WorldConfig};

#[test]
fn invalid_edit_has_no_clock_or_inventory_effect() {
    let mut s = GearSystem::empty();
    s.command(0, b"bag_add 1 cloth").unwrap();
    let before = s.save();
    for cmd in [
        "lamp_switch 99 1",
        "lamp_add 1 3 0 0 0 east",
        "bag_absorb 1 base:pack_cloth 1 1",
        "unknown",
    ] {
        assert!(s.command(500, cmd.as_bytes()).is_err());
        assert_eq!(before, s.save());
    }
}
#[test]
fn switch_accounts_for_partial_interval_before_changing_state() {
    let world = ModuleSet::new()
        .add(GearModule)
        .build(WorldConfig::default())
        .unwrap();
    assert!(world.handle("item", "base:pack_cloth").is_some());
    assert!(world.handle("block", "base:tool_rack").is_some());
    assert!(world.revision(GEAR_ID).is_some());
    let mut s = GearSystem::empty();
    s.command(0, b"lamp_add 1 2 0 5 0 east").unwrap();
    s.command(27, b"lamp_switch 1 1").unwrap();
    s.command(101, b"bag_add 1 cloth").unwrap();
    let before = s.save();
    assert!(s.command(239, b"lamp_switch 1 2").is_err());
    assert_eq!(s.save(), before);
    s.command(240, b"lamp_switch 1 0").unwrap();
    assert_eq!(s.snapshot().total_lamp_energy, 1);
    let mut s = s.restore(s.version(), &s.save()).unwrap();
    s.command(801, b"lamp_switch 1 1").unwrap();
    s.command(988, b"lamp_switch 1 0").unwrap();
    assert_eq!(s.snapshot().total_lamp_energy, 2);
}
