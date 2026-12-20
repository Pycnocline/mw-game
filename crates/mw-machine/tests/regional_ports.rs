//! 共享端口额度由本轮首个申请决定。续批会改变在制与开工的顺序。
mod common;
use common::{port, source, stamp, ORE, PLATE};
use mw_machine::{
    Factory, Inventory, Machine, OrderSelector, Plant, ProductionCursor, ProductionMirror,
};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, PageExecutor, Port, Source, Wait};
use std::sync::Arc;

struct Pages;
impl PageExecutor for Pages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, part) in data.chunks_mut(size).enumerate().rev() {
            f(i * size, part);
        }
    }
}

fn factory(first_width: u8) -> Factory {
    let mut grid = Grid::new(GridSpec {
        nodes: 2,
        links: vec![Link {
            a: 0,
            b: 1,
            kind: LinkKind::Cable { rated_tier: 0 },
            capacity: 3000,
        }],
        sources: vec![Source {
            port: Port {
                width: 255,
                ..port(0, 0)
            },
            ..source(2500)
        }],
        stores: vec![],
    });
    grid.set_free_output(0, 2500);
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    for id in 0..1024 {
        let shared = id < 6;
        let face = Port {
            width: if id == 0 { first_width } else { 1 },
            ..port(1, if shared { 1 } else { id })
        };
        let mut m = Machine::new(0, 1, face, Inventory::new(10_000), Inventory::new(10_000));
        m.input.insert(ORE, 10_000);
        let mut recipe = stamp();
        recipe.modes[0].power = 2;
        recipe.modes[0].duration_ms = if id == 0 { 11 } else { 17 };
        m.set_order(recipe, 100, 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

#[test]
fn different_widths_on_the_same_port_cannot_prove_continuous_power() {
    // 时刻 0，首个端口宽度 2，额度 20 足够六台各取 2。时刻 11，首台完工，
    // 另五台在制先申请，按宽度 1 的额度 10 正好用尽，首台必须等待到时刻 17。
    let mut fast = factory(2);
    let mut serial = factory(2);
    let orders: Arc<OrderSelector> = Arc::new(|_, _| None);
    let mut cursor = ProductionCursor::default();
    let mut mirror = ProductionMirror::default();
    for (t, power, energy, seq) in [
        (0, 2048, 0, 1),
        (11, 2046, 22, 1),
        (13, 2046, 22, 1),
        (17, 2048, 22, 2),
        (19, 2048, 26, 2),
    ] {
        fast.tick_indexed(t, &Pages, &orders, |_| {}).unwrap();
        serial.tick_with_orders(t, &*orders).unwrap();
        assert_eq!(fast.plant.flows().source_out, [power], "at {t}");
        assert_eq!(fast.plant.flows(), serial.plant.flows(), "at {t}");
        if t == 11 {
            assert_eq!(
                fast.plant.flows().loads.last().unwrap().wait,
                Wait::PortLimit
            );
        }
        assert!(mirror.apply(cursor.read(&fast.plant, ORE, PLATE, &Pages)));
        let first = mirror.row(0).unwrap();
        assert_eq!((first.energy_used, first.next_seq), (energy, seq), "at {t}");
        assert_eq!(first, serial.plant.production_snapshot(ORE, PLATE)[0]);
        assert_eq!(*fast.plant.machine(0), *serial.plant.machine(0), "at {t}");
    }
}

#[test]
fn consistent_narrow_ports_keep_per_machine_grants_and_waits() {
    let mut fast = factory(1);
    let mut serial = factory(1);
    let orders: Arc<OrderSelector> = Arc::new(|_, _| None);
    for t in [0, 0, 7, 11, 13, 17, 18, 33, 51] {
        fast.tick_indexed(t, &Pages, &orders, |_| {}).unwrap();
        serial.tick_with_orders(t, &*orders).unwrap();
        assert!(fast.plant.district_stats().is_some());
        assert_eq!(fast.plant.flows(), serial.plant.flows(), "at {t}");
        for id in 0..6 {
            assert_eq!(
                *fast.plant.machine(id),
                *serial.plant.machine(id),
                "{id} at {t}"
            );
        }
    }
}
