//! 同一批货只能在输出、线路、输入三者之一。入库也必须让订阅者看到。
use mw_machine::{
    register_machine_blocks, Inventory, Machine, Mode, ProductionCursor, ProductionMirror, Recipe,
    RegionalFreight,
};
use mw_mod_machine::Workshop;
use mw_power::{Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use mw_world::Registry;

fn shop(count: usize) -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let plant = &mut shop.factory.plant;
    let port = |node, seq| Port {
        node,
        seq,
        tier: 7,
        width: 10,
    };
    *plant.grid_mut() = Grid::new(GridSpec {
        nodes: 3,
        links: (1..=2)
            .map(|b| Link {
                a: 0,
                b,
                capacity: 20000,
                kind: LinkKind::Cable { rated_tier: 7 },
            })
            .collect(),
        sources: vec![Source {
            port: port(0, 0),
            kind: SourceKind::Free,
            priority: 0,
            max_output: 20000,
        }],
        stores: vec![],
    });
    plant.grid_mut().set_free_output(0, 20000);
    for id in 0..count {
        let mut m = Machine::new(
            7,
            1,
            port(1 + id % 2, 1 + id as u32),
            Inventory::new(64),
            Inventory::new(64),
        );
        m.input.insert(1, 40);
        m.set_order(
            Recipe {
                id: 1,
                min_tier: 0,
                inputs: vec![(1, 1)],
                outputs: vec![(1, 1)],
                modes: vec![Mode {
                    duration_ms: 100,
                    power: 10,
                }],
                fluids: Default::default(),
            },
            40,
            0,
        )
        .unwrap();
        plant.add_machine(m);
    }
    shop
}

#[test]
fn segmented_matches_single_advance_and_mirror_across_two_districts() {
    let mut w = shop(1024);
    let mut other = shop(1024);
    let wire = |w: &Workshop| {
        let mut f = RegionalFreight::new(&w.factory.plant, 100, 1).unwrap();
        f.connect(0, 513, 1, 2).unwrap();
        f
    };
    let mut f = wire(&w);
    let mut g = wire(&other);
    let mut cursor = ProductionCursor::default();
    let mut mirror = ProductionMirror::default();
    let pool = Workshop::production_pages(None);
    for dt in [0, 97, 3, 100, 99, 1, 451, 149] {
        w.advance_regions(dt, None, &mut f).unwrap();
        let plant = &w.factory.plant;
        assert_eq!(plant.district_stats().unwrap().regions, 2);
        let change = cursor.read(plant, 1, 1, &pool);
        if w.now_ms() == 100 {
            assert_eq!(change.changed_pages(), 1);
        }
        if w.now_ms() == 300 {
            assert_eq!(change.changed_pages(), 2);
        }
        assert!(mirror.apply(change));
        for id in [0, 513] {
            let row = mirror.row(id).unwrap();
            let m = plant.machine(id);
            assert_eq!(
                (row.input, row.output),
                (m.input.count(1), m.output.count(1))
            );
        }
        assert_eq!(f.delivered(), (w.now_ms() / 100).saturating_sub(2));
        assert_eq!(f.in_transit(), (w.now_ms() / 100).min(2));
    }
    other.advance_regions(900, None, &mut g).unwrap();
    assert_eq!(f.in_transit(), g.in_transit());
    assert_eq!(
        w.factory.plant.production_snapshot(1, 1),
        other.factory.plant.production_snapshot(1, 1)
    );
    assert_eq!(w.factory.plant.machine(0).output.count(1), 0);
    assert_eq!(w.factory.plant.machine(513).input.count(1), 37);
}

#[test]
fn destination_removed_or_full_keeps_goods_until_dismantled_once() {
    let mut w = shop(2);
    let mut f = RegionalFreight::new(&w.factory.plant, 100, 1).unwrap();
    assert!(f.connect(0, 1, 1, 0).is_err());
    let id = f.connect(0, 1, 1, 2).unwrap();
    assert!(f.exchange(&mut w.factory.plant).is_err());
    w.factory.plant.machine_mut(1).input.insert(1, 24);
    w.factory.plant.machine_mut(1).cancel_order();
    w.advance_regions(400, None, &mut f).unwrap();
    assert!(f.exchange(&mut w.factory.plant).is_err());
    assert_eq!((f.delivered(), f.in_transit()), (0, 2));
    w.factory.plant.remove_machine(1).unwrap();
    w.advance_regions(500, None, &mut f).unwrap();
    assert_eq!(f.delivered(), 0);
    assert_eq!(w.factory.plant.machine(0).output.count(1), 7);
    assert_eq!(
        f.disconnect(id)
            .unwrap()
            .iter()
            .map(|s| s.count)
            .sum::<u32>(),
        2
    );
    assert_eq!(f.in_transit(), 0);
    assert!(f.disconnect(id).unwrap().is_empty());
}

#[test]
fn releasing_backpressure_cannot_credit_capacity_to_the_previous_service() {
    let mut w = shop(2);
    let p = &mut w.factory.plant;
    p.machine_mut(0).cancel_order();
    p.machine_mut(0).output.insert(1, 64);
    p.machine_mut(1).cancel_order();
    p.machine_mut(1).input.insert(1, 24);
    let mut f = RegionalFreight::new(p, 100, 4).unwrap();
    f.connect(0, 1, 1, 2).unwrap();
    w.advance_regions(300, None, &mut f).unwrap();
    assert_eq!((f.delivered(), f.in_transit()), (0, 8));
    w.advance_scheduled(100, None, |_| {}).unwrap();
    let p = &mut w.factory.plant;
    p.machine_mut(1).input.extract(1, 8);
    f.exchange(p).unwrap();
    assert_eq!((f.delivered(), f.in_transit()), (4, 8));
}
