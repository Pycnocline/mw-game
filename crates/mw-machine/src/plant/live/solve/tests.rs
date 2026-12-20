//! 对照逐事件推进，验证外设申请变长、缩短和等长改量时的设备授权与回调。
use super::{LoadReq, PageExecutor, Plant, PowerClient};
use crate::{Factory, Inventory, Machine, Mode, OrderSelector, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec, Port, Source, SourceKind};
use std::sync::{Arc, Mutex};

struct Serial;

impl PageExecutor for Serial {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate() {
            f(i * size, page);
        }
    }
}

fn port(seq: u32) -> Port {
    Port {
        node: 0,
        tier: 2,
        width: 1,
        seq,
    }
}

type Steps = Arc<Mutex<Vec<(u64, Vec<u64>)>>>;
struct Probe(Steps);

impl PowerClient for Probe {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let demands: &[u64] = match now {
            0..=2 => &[3],
            3 => &[5],
            4..=5 => &[2, 4],
            6 => &[],
            _ => &[1],
        };
        demands
            .iter()
            .map(|&demand| LoadReq {
                id: usize::MAX,
                port: port(300),
                min_tier: 0,
                demand,
            })
            .collect()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        Some(now + 1)
    }

    fn step(&mut self, now: u64, grants: &[u64]) {
        self.0.lock().unwrap().push((now, grants.to_vec()));
    }
}

fn setup() -> (Factory, Steps) {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![Source {
            port: port(0),
            kind: SourceKind::Free,
            max_output: 25,
            priority: 0,
        }],
        ..GridSpec::default()
    });
    grid.set_free_output(0, 25);
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    for i in 0..=256 {
        let mut m = Machine::new(2, 1, port(i + 1), Inventory::new(10), Inventory::new(10));
        if i == 0 || i == 256 {
            let recipe = Recipe {
                id: i,
                inputs: vec![(1, 1)],
                outputs: vec![(2, 1)],
                fluids: Default::default(),
                min_tier: 0,
                modes: vec![Mode {
                    duration_ms: 9,
                    power: if i == 0 { 20 } else { 5 },
                }],
            };
            m.input.insert(1, 10);
            m.set_order(recipe, 10, 0).unwrap();
        }
        plant.add_machine(m);
    }
    let steps = Steps::default();
    plant.add_client(Box::new(Probe(steps.clone())));
    (Factory::new(plant), steps)
}

#[test]
fn changing_external_loads_preserve_grants_offsets_and_client_steps() {
    let (mut reference, expected) = setup();
    let (mut live, actual) = setup();
    let orders: Arc<OrderSelector> = Arc::new(|_, _| None);
    for t in [0, 1, 2, 3, 4, 5, 6, 7, 9, 15, 21] {
        reference.tick_with_orders(t, |_, _| None).unwrap();
        live.tick_indexed(t, &Serial, &orders, |_| {}).unwrap();
        assert_eq!(reference.plant.flows(), live.plant.flows(), "t={t}");
        assert_eq!(*expected.lock().unwrap(), *actual.lock().unwrap());
        for id in [0, 256] {
            assert_eq!(*reference.plant.machine(id), *live.plant.machine(id));
        }
    }
}
