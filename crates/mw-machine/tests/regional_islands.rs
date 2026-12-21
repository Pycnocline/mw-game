//! 独立节点与燃料支路按同一时刻对照逐事件工厂，逐台核对授权、库存和燃料。
mod common;
use common::{source, stamp, EventAllocator, ReversePages, ORE, PLATE};
use mw_machine::{
    Factory, Inventory, Machine, OrderSelector, Plant, ProductionCursor, ProductionMirror,
};
use mw_power::{
    Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind, Wait,
};
use std::sync::Arc;

const COUNT: usize = 1025;
const LAST: usize = COUNT - 1;

struct Station {
    source: Source,
    port: Port,
    fuel: u64,
    demand: u64,
}

impl Station {
    fn new(node: usize) -> Self {
        let port = Port {
            node,
            seq: 0,
            tier: 1,
            width: 1,
        };
        Self {
            source: Source {
                port,
                kind: SourceKind::Fuel,
                ..source(30)
            },
            port: Port { seq: 1, ..port },
            fuel: 60_000,
            demand: 20,
        }
    }
}

fn build(stations: &[Station], allocator: Box<dyn Allocator>) -> Factory {
    let mut grid = Grid::new(GridSpec {
        nodes: COUNT,
        sources: stations.iter().map(|s| s.source).collect(),
        ..Default::default()
    });
    for (i, s) in stations.iter().enumerate() {
        match s.source.kind {
            SourceKind::Fuel => grid.add_fuel(i, s.fuel),
            SourceKind::Free => grid.set_free_output(i, s.source.max_output),
        }
    }
    let mut plant = Plant::new(grid, allocator);
    for (i, s) in stations.iter().enumerate() {
        let mut m = Machine::new(1, 1, s.port, Inventory::new(30_000), Inventory::new(30_000));
        m.input.insert(ORE, 30_000);
        let mut recipe = stamp();
        recipe.modes[0].duration_ms = [11, 17, 23][i % 3];
        recipe.modes[0].power = s.demand;
        m.set_order(recipe, 300, 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

struct Pair {
    plain: Factory,
    fast: Factory,
    policy: Arc<OrderSelector>,
    cursor: ProductionCursor,
    mirror: ProductionMirror,
}

impl Pair {
    fn new(configure: impl FnOnce(&mut [Station])) -> Self {
        let mut stations: Vec<_> = (0..COUNT).map(Station::new).collect();
        configure(&mut stations);
        Self {
            plain: build(&stations, Box::new(EventAllocator)),
            fast: build(&stations, Box::new(FlowAllocator)),
            policy: Arc::new(|_, _| None),
            cursor: ProductionCursor::deferred(),
            mirror: ProductionMirror::default(),
        }
    }

    fn both(&mut self) -> [&mut Plant; 2] {
        [&mut self.plain.plant, &mut self.fast.plant]
    }

    fn step(&mut self, now: u64) {
        self.plain.tick_with_orders(now, &*self.policy).unwrap();
        self.fast
            .tick_indexed(now, &ReversePages, &self.policy, |_| {})
            .unwrap();
        let (plain, fast) = (&self.plain.plant, &self.fast.plant);
        assert_eq!(fast.now_ms(), now);
        assert_eq!(fast.flows(), plain.flows(), "flows at {now}");
        let delta = self.cursor.read(fast, ORE, PLATE, &ReversePages);
        assert!(self.mirror.apply(delta));
        let expected = plain.production_snapshot(ORE, PLATE);
        assert_eq!(fast.production_snapshot(ORE, PLATE), expected);
        for (id, row) in expected.iter().enumerate() {
            assert_eq!(fast.grid().fuel(id), plain.grid().fuel(id), "fuel {id}");
            assert_eq!(self.mirror.row(id).as_ref(), Some(row), "row {id} at {now}");
            assert_eq!(
                *fast.machine(id),
                *plain.machine(id),
                "machine {id} at {now}"
            );
        }
    }
}

#[test]
fn isolated_fuel_tracks_elapsed_time_and_top_ups_across_completions() {
    // 电源与机器分别编号，同一节点两端的序号可以重合。
    let mut pair = Pair::new(|s| s[0].port.seq = s[0].source.port.seq);
    for t in [0, 1, 11, 17, 23, 67, 390] {
        pair.step(t);
        assert!(pair.fast.plant.district_stats().is_some());
        assert_eq!(pair.fast.plant.grid().fuel(LAST), 60_000 - t * 20);
    }
    // 补燃料前后供给均达额定值，可用功率的版本号不会变化。
    for plant in pair.both() {
        plant.grid_mut().add_fuel(256, 123);
    }
    for t in [390, 391, 1100] {
        pair.step(t);
        assert_eq!(pair.fast.plant.grid().fuel(256), 60_123 - t * 20);
    }
}

#[test]
fn dry_last_station_recovers_at_the_next_probe() {
    let mut pair = Pair::new(|s| s[LAST].fuel = 0);
    for t in [0, 999, 1000] {
        pair.step(t);
        assert!(pair.fast.plant.district_stats().is_none());
        assert_eq!(pair.fast.plant.machine_state(LAST).energy_used, 0);
    }
    for p in pair.both() {
        p.grid_mut().add_fuel(LAST, 40_000);
    }
    pair.step(1001);
    assert!(pair.fast.plant.district_stats().is_some());
    assert_eq!(pair.fast.plant.grid().fuel(LAST), 39_980);
}

#[test]
fn first_grant_accounts_for_a_running_tail_and_an_idle_first_machine() {
    let mut pair = Pair::new(|s| {
        s[0].fuel = 0;
        s[0].demand = 10;
    });
    for f in [&mut pair.plain, &mut pair.fast] {
        f.tick_with_orders(4, &*pair.policy).unwrap();
        f.plant.grid_mut().add_fuel(0, 6000);
    }
    for t in [4, 4, 11, 15, 15, 34] {
        pair.step(t);
    }
    assert_eq!(pair.fast.plant.district_stats().unwrap().regions, COUNT);
}

#[test]
fn empty_tank_at_completion_cannot_start_the_next_batch() {
    let mut pair = Pair::new(|s| {
        s[0].fuel = 11 * 20;
        s[LAST].fuel = 5 * 20 + 5;
    });
    for t in [0, 3, 5, 10, 11, 19] {
        pair.step(t);
    }
    let p = &pair.fast.plant;
    assert_eq!(p.grid().fuel(LAST), 5);
    assert_eq!(p.machine_state(LAST).energy_used, 100);
    assert_eq!(p.grid().fuel(0), 0);
    assert!(p.machine_state(0).batches.is_empty());
    assert_eq!(p.machine(0).input.count(ORE), 29_900);
    assert_eq!(p.machine(0).output.count(PLATE), 100);
    for plant in pair.both() {
        plant.grid_mut().add_fuel(0, 11 * 20);
        plant.grid_mut().add_fuel(LAST, 15);
    }
    pair.step(19);
    assert_eq!(pair.fast.plant.machine(0).input.count(ORE), 29_800);
    pair.step(30);
    assert_eq!(pair.fast.plant.machine_state(LAST).energy_used, 120);
    assert_eq!(pair.fast.plant.machine(0).output.count(PLATE), 200);
}

#[test]
fn a_long_step_without_reads_stops_charging_at_fuel_exhaustion() {
    let mut pair = Pair::new(|s| s[0].fuel = 187 * 20 + 3);
    // 不读中间设备，确保退出窗口时会把尚未落到机器对象的时钟一起结清。
    for t in [1, 23, 110] {
        pair.fast
            .tick_indexed(t, &ReversePages, &pair.policy, |_| {})
            .unwrap();
    }
    pair.step(1000);
    let p = &pair.fast.plant;
    assert_eq!(p.grid().fuel(0), 3);
    assert_eq!(p.machine(0).output.count(PLATE), 17 * 100);
    assert_eq!(p.machine(0).input.count(ORE), 30_000 - 17 * 100);
    assert_eq!(p.machine_state(1).energy_used, 1000 * 20);
}

#[test]
fn free_output_can_change_twice_without_advancing_a_fuel_meter() {
    let mut pair = Pair::new(|s| s[256].source.kind = SourceKind::Free);
    pair.step(12);
    for (t, power) in [(12, 0), (12, 30), (16, 30), (16, 19), (27, 19), (27, 30)] {
        for p in pair.both() {
            p.grid_mut().set_free_output(256, power);
        }
        pair.step(t);
    }
    pair.step(28);
    assert_eq!(pair.fast.plant.machine_state(256).energy_used, 17 * 20);
    assert_eq!(pair.fast.plant.grid().fuel(255), 60_000 - 28 * 20);
}

#[test]
fn shared_load_port_cannot_draw_two_batches_despite_spare_supply() {
    let mut pair = Pair::new(|s| {
        s[0].source.port.width = 2;
        s[0].source.max_output = 60;
        s[1].port = s[0].port;
    });
    pair.step(0);
    assert_eq!(pair.fast.plant.flows().loads[1].wait, Wait::PortLimit);
    pair.step(10);
    assert_eq!(pair.fast.plant.grid().fuel(0), 60_000 - 10 * 20);
    assert_eq!(pair.fast.plant.machine_state(1).energy_used, 0);
    pair.step(40);
}

#[test]
fn two_generators_at_one_node_share_demand_in_priority_order() {
    let mut pair = Pair::new(|s| {
        s[0].source.max_output = 8;
        s[1].source.port.node = 0;
        s[1].source.port.seq = 2;
        s[1].source.priority = 2;
    });
    pair.step(13);
    let p = &pair.fast.plant;
    assert_eq!(&p.flows().source_out[..2], &[8, 12]);
    assert_eq!(p.grid().fuel(0), 60_000 - 13 * 8);
    assert_eq!(p.grid().fuel(1), 60_000 - 13 * 12);
    assert_eq!(p.machine_state(1).energy_used, 0);
}

#[test]
fn mixed_power_keeps_the_order_of_running_and_starting_requests() {
    let mut pair = Pair::new(|s| s[0].demand = 10);
    for t in [0, 11, 11, 12, 17, 23, 34, 51] {
        pair.step(t);
        assert!(pair.fast.plant.district_stats().is_some());
    }
    assert_eq!(pair.fast.plant.grid().fuel(0), 60_000 - 51 * 10);
}

#[test]
fn reducing_one_cable_below_demand_stops_only_its_fuel_branch() {
    let mut pair = Pair::new(|_| {});
    for p in pair.both() {
        let links = [0, LAST]
            .into_iter()
            .enumerate()
            .map(|(i, a)| Link {
                a,
                b: COUNT + i,
                kind: LinkKind::Cable { rated_tier: 1 },
                capacity: 20,
            })
            .collect();
        p.grid_mut().set_network(COUNT + 2, links);
        p.set_machine_node(0, COUNT);
        p.set_machine_node(LAST, COUNT + 1);
    }
    pair.step(7);
    assert_eq!(pair.fast.plant.flows().link_used, [20, 20]);
    for p in pair.both() {
        let mut link = p.remove_cable(0).unwrap();
        link.capacity = 19;
        p.insert_cable(0, link).unwrap();
    }
    pair.step(7);
    pair.step(27);
    let p = &pair.fast.plant;
    assert_eq!(p.flows().link_used, [0, 20]);
    assert_eq!(p.grid().fuel(0), 60_000 - 7 * 20);
    assert_eq!(p.grid().fuel(LAST), 60_000 - 27 * 20);
}
