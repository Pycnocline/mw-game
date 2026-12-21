//! 每个场景独立报告五项契约结果。任何一项失败都不阻止其它模块接受核验。
use super::*;
use mw_runtime::MemoryStore;

macro_rules! scenarios {
    ($($name:ident),+ $(,)?) => {
        #[test]
        fn covers_every_registration() {
            use std::collections::BTreeSet;
            let expected = [$(concat!("base:", stringify!($name))),+];
            let all = catalog::catalog();
            assert_eq!(all.len(),expected.len());
            assert_eq!(all.iter().map(|c|c.id).collect::<BTreeSet<_>>(),BTreeSet::from(expected));
        }
        $(
            #[test]
            fn $name() {
                let c = catalog::catalog().into_iter().find(|c|c.id==concat!("base:",stringify!($name))).unwrap();
                roundtrip(c);
                disabled(c);
            }
        )+
    };
}
scenarios!(
    power,
    block_power,
    machine,
    structure,
    logistics,
    vault,
    fluidfield,
    drops,
    thermal,
    gridstore,
    farm,
    diet,
    research,
    survey,
    claims,
    gear,
    economy,
    husbandry,
    culture,
    reactor,
    combat,
    magic,
    endgame,
    worldext,
    gates,
    automation,
    settle,
    chronicle,
    waypoints,
);

fn roundtrip(c: Scenario) {
    let mut reference = c.build(1).unwrap();
    c.apply(&mut reference, false).unwrap();
    reference.advance(c.ms).unwrap();
    for n in [1, 2, 4, 8] {
        let mut w = c.build(n).unwrap();
        c.apply(&mut w, true).unwrap();
        let split = c.ms * (n as u64 + 1) / 11;
        w.advance(split).unwrap();
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut restored = c.build(n).unwrap();
        restored
            .load(&mut store)
            .unwrap_or_else(|e| panic!("{} {e:?}", c.id));
        assert_eq!(w.digest(), restored.digest(), "{} 读档", c.id);
        let mut remaining = c.ms - split;
        let mut seed = (n as u64).wrapping_mul(7919);
        while remaining > 0 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let step = (1 + seed % (c.ms / 7 + 1)).min(remaining);
            restored.advance(step).unwrap();
            remaining -= step;
        }
        assert_eq!(reference.digest(), restored.digest(), "{} {n} 线程", c.id);
    }
}

fn disabled(c: Scenario) {
    let mut set = ModuleSet::new();
    set.add(mw_mod_power::PowerModule::new(mw_mod_power::Strategy::Flow));
    extend(&mut set, None, None).unwrap();
    set.disable(c.id);
    let mut w = set
        .build(WorldConfig::default())
        .unwrap_or_else(|e| panic!("禁用 {} 后 {e:?}", c.id));
    assert!(w.revision(c.id).is_none());
    let mut first = 0;
    for other in catalog::catalog() {
        if c.id != other.id {
            other
                .apply_from(&mut w, true, first, true)
                .unwrap_or_else(|e| panic!("停用 {} 后 {e}", c.id));
            assert!(
                w.revision(other.id).is_some_and(|r| r > 0),
                "{} 应已运行",
                other.id
            );
        }
        first += other.commands.len() as u64;
    }
    w.advance(3100).unwrap();
    if c.id != "base:machine" {
        let machine = &w
            .snapshot::<mw_mod_machine::MachineSnapshot>()
            .unwrap()
            .1
            .machines[0];
        let expected = if c.id == "base:block_power" { 0 } else { 3 };
        assert_eq!(machine.output_total, expected, "停用 {} 后的供电", c.id);
    }
    if c.id != "base:logistics" {
        let freight = w
            .snapshot::<mw_mod_logistics::LogisticsSnapshot>()
            .unwrap()
            .1;
        assert_eq!(freight.items_stored + freight.items_in_transit, 64);
        assert!(freight.chests[1].total > 0);
    }
    let mut state = MemoryStore::default();
    w.save(&mut state).unwrap();
    let saved = w.digest();
    w.advance(31).unwrap();
    w.load(&mut state).unwrap();
    assert_eq!(saved, w.digest(), "停用 {} 后仍能恢复", c.id);
}
