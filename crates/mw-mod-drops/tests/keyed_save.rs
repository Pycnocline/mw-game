//! v2 差量编码、`command_as`、存档往返与 v1 迁移、宿主地形与世界内命令。

mod common;

use common::*;
use mw_mod_drops::{
    DropsDomain, DropsRead, DropsSnapshot, DropsStage, DropsSystem, Intent, DROPS_ID,
};
use mw_runtime::action::{Domain, Stage};
use mw_runtime::{BuildError, Builder, Module, ModuleSet, RawCmd, System, World, WorldConfig};
use std::sync::Arc;

#[test]
fn stage_round_trips_and_rejects_corruption() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 10, 0)).unwrap();
    let mut stage = DropsStage::default();
    for intent in [take(0, 4), spawn(dyed("gear", 9), 2, 100)] {
        let c = DropsDomain::check(&s, &intent).unwrap();
        DropsDomain::apply(&s, &mut stage, &c.plan).unwrap();
    }
    let bytes = stage.encode();
    assert_eq!(DropsStage::decode(&bytes).unwrap(), stage);
    for cut in 0..bytes.len() {
        assert!(DropsStage::decode(&bytes[..cut]).is_err(), "cut {cut}");
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(DropsStage::decode(&extra).is_err());
}

#[test]
fn command_as_applies_a_stage_atomically() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 10, 0)).unwrap();
    let c = DropsDomain::check(&s, &take(0, 4)).unwrap();
    let mut stage = DropsStage::default();
    DropsDomain::apply(&s, &mut stage, &c.plan).unwrap();
    let rev = s.rev();
    let out = s.command_as(1, 0, &stage.encode()).unwrap();
    assert_eq!(out, (rev + 1).to_le_bytes());
    assert_eq!(s.get(0).unwrap().count, 6);
    // 余量大于现有件数：整体拒绝，状态不变。
    let mut bad = DropsStage::default();
    bad.set_remaining_for_test(0, 99);
    assert!(s.command_as(1, 0, &bad.encode()).is_err());
    assert_eq!(s.get(0).unwrap().count, 6);
    assert_eq!(s.rev(), rev + 1);
}

#[test]
fn v2_save_round_trips_keys_and_data_and_old_v1_bytes_migrate() {
    let mut s = sys();
    run(&mut s, &spawn(dyed("stone", 7), 10, 0)).unwrap();
    run(&mut s, &spawn(plain("gear"), 2, 500)).unwrap();
    run(&mut s, &take(0, 3)).unwrap();
    assert_eq!(s.version(), 2);
    let bytes = s.save();
    let back = s.restore(2, &bytes).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.get(0).unwrap().key, dyed("stone", 7));
    assert_eq!(back.snapshot().total_picked, 3);
    assert_eq!(back.get(1).unwrap().delay_ms, 500, "冷却随档保留");
    // 旧档：未接物品表的系统写出 v1，接了物品表的系统读它，数据号为空。
    let mut old = DropsSystem::empty();
    old.spawn([0.5, 5.0, 0.5], [0.0; 3], 1, 4, 0.0);
    let v1 = old.save();
    let migrated = s.restore(1, &v1).unwrap();
    assert_eq!(migrated.get(0).unwrap().key, plain("gear"));
    assert_eq!(migrated.version(), 2);
    // 未接物品表不认 v2。
    assert!(DropsSystem::empty().restore(2, &bytes).is_err());
    for cut in 0..bytes.len() {
        assert!(s.restore(2, &bytes[..cut]).is_err(), "cut {cut}");
    }
}

struct HostModule(i32);
impl Module for HostModule {
    fn id(&self) -> &'static str {
        DROPS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.registry().kind("entity");
        b.registry().ids("entity", ["base:item_drop".into()])?;
        let d = DropsSystem::empty()
            .with_items(items())
            .with_field(Arc::new(Floor(self.0)));
        b.system(d)
    }
}

fn world_with_floor(floor: i32) -> World {
    let mut set = ModuleSet::new();
    set.add(HostModule(floor));
    set.build(WorldConfig {
        seed: 1,
        tick_ms: 50,
        threads: 1,
    })
    .unwrap()
}

#[test]
fn host_field_decides_where_drops_rest_and_stage_commands_run_in_a_world() {
    let rest = |floor: i32| {
        let mut w = world_with_floor(floor);
        let mut stage = DropsStage::default();
        let sys = DropsSystem::empty().with_items(items());
        let high = Intent::Spawn {
            pos: [0.5, 30.5, 0.5],
            vel: [0.0; 3],
            key: plain("stone"),
            count: 5,
            delay_ms: 0,
        };
        let c = DropsDomain::check(&sys, &high).unwrap();
        DropsDomain::apply(&sys, &mut stage, &c.plan).unwrap();
        let rc = w
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player: 1,
                op: 1,
                expected_revision: 0,
                payload: stage.encode(),
            })
            .unwrap();
        assert_eq!(rc.output.len(), 8);
        w.advance(4_000).unwrap();
        let snap = w.snapshot::<DropsSnapshot>().unwrap().1;
        assert_eq!(snap.total_spawned, 5);
        snap.drops[0].pos[1]
    };
    assert!(rest(10) > rest(0) + 5.0);
}
