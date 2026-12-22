//! 汇总规则。期望值按设计文档的数值表手算。

use mw_rack::{
    stack_of, Appliance, Cabinet, Catalog, CatalogError, Effect, Slot, Software, Stack, Tier,
    Totals,
};

fn unit(name: &str) -> Slot {
    Slot::Appliance(format!("base:{name}"))
}

fn server(cpu: Tier, memory: Tier, name: &str) -> Slot {
    Slot::Server {
        cpu: Some(cpu),
        memory: Some(memory),
        software: Some(format!("base:{name}")),
    }
}

fn full(slots: impl Into<Vec<Slot>>) -> Cabinet {
    Cabinet {
        slots: slots.into(),
        full: true,
    }
}

#[test]
fn server_room_adds_up() {
    use Tier::{One, Three, Two};
    let racks = [
        full([
            server(Three, Three, "order_scheduler"),
            server(Three, Two, "order_scheduler"),
            server(Two, Three, "indexer"),
            server(One, Three, "cache"),
        ]),
        full([
            server(Two, Two, "load_scheduler"),
            server(One, Three, "forecaster"),
            unit("camera_unit"),
            Slot::Empty,
        ]),
    ];
    let t = Totals::of(&Catalog::builtin(), &racks);
    assert_eq!((t.units, t.slots), (32 + 32, 8 + 4));
    assert_eq!((t.index_points, t.cache_kinds), (4, 24));
    assert_eq!((t.grid_rules, t.grid_react_ticks), (8, 5));
    assert_eq!((t.forecast_minutes, t.forecast_every_ticks), (10, 200));
    assert_eq!((t.camera_feeds, t.camera_fps), (4, 1));
    assert_eq!(t.power, 66 + 59 + 38 + 26 + 31 + 26 + 8);
}

#[test]
fn unpowered_cabinet_gives_half_and_draws_the_same() {
    let slots = vec![
        unit("process_unit_1"),
        unit("process_unit_2"),
        unit("load_unit"),
        Slot::Empty,
    ];
    let t = Totals::of(&Catalog::builtin(), &[Cabinet { slots, full: false }]);
    // 整柜 3 个调度位减半取 1；规则 4 条减半为 2，反应间隔不变。
    assert_eq!((t.slots, t.grid_rules, t.grid_react_ticks), (1, 2, 20));
    assert_eq!(t.power, 3 + 5 + 8);
}

#[test]
fn caps_apply_and_order_does_not_matter() {
    let a = full([
        server(Tier::Three, Tier::One, "indexer"),
        unit("index_unit"),
        server(Tier::One, Tier::Three, "cache"),
        unit("cache_unit"),
    ]);
    let b = full([
        server(Tier::One, Tier::One, "load_scheduler"),
        unit("load_unit"),
        server(Tier::Three, Tier::One, "load_scheduler"),
        Slot::Empty,
    ]);
    let catalog = Catalog::builtin();
    let forward = Totals::of(&catalog, [&a, &b]);
    let mut reversed = b.clone();
    reversed.slots.reverse();
    assert_eq!(forward, Totals::of(&catalog, [&reversed, &a]));
    assert_eq!((forward.index_points, forward.cache_kinds), (12, 24));
    // 规则同为 4 条时取反应最快的。
    assert_eq!((forward.grid_rules, forward.grid_react_ticks), (4, 1));
}

#[test]
fn unknown_and_bare_devices() {
    let slots = [
        Slot::Appliance("gone:unit".into()),
        Slot::Server {
            cpu: Some(Tier::One),
            memory: Some(Tier::One),
            software: None,
        },
        server(Tier::One, Tier::One, "gone"),
        Slot::Empty,
    ];
    let t = Totals::of(&Catalog::builtin(), &[full(slots)]);
    assert_eq!(
        t,
        Totals {
            power: 16 + 16,
            ..Totals::default()
        }
    );
}

#[test]
fn mod_entries_are_checked() {
    let mut c = Catalog::builtin();
    let soft = |id: &str| Software {
        id: id.into(),
        rows: Vec::new(),
    };
    assert_eq!(
        c.add_software(soft("base:cache")),
        Err(CatalogError::Duplicate("base:cache".into()))
    );
    assert_eq!(
        c.add_software(soft("cache")),
        Err(CatalogError::BadId("cache".into()))
    );
    let twice = Appliance {
        id: "mod:twice".into(),
        power: 1,
        effects: vec![(Effect::Units, 1), (Effect::Units, 2)],
    };
    assert_eq!(
        c.add_appliance(twice),
        Err(CatalogError::RepeatedEffect("mod:twice".into()))
    );
    assert!(c.add_software(soft("mod:learning")).is_ok());
}

#[test]
fn columns_split_from_the_bottom_every_three() {
    let at = |run, i| stack_of(run, i).map(|s| (s.base, s.height));
    assert_eq!(at(1, 0), Some((0, 1)));
    assert_eq!(at(3, 2), Some((0, 3)));
    // 第 4 格另起一柜。
    assert_eq!(at(4, 3), Some((3, 1)));
    assert_eq!(stack_of(5, 1), Some(Stack { base: 0, height: 3 }));
    assert_eq!(at(5, 4), Some((3, 2)));
    assert_eq!(stack_of(2, 2), None);
}
