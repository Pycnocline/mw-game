use crate::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;

struct Meter {
    start: u32,
    count: u32,
    grants: Shared<Vec<Power>>,
}

impl PowerClient for Meter {
    fn refuel(&mut self, grid: &mut Grid, now: u64) {
        grid.set_free_output(0, if (501..650).contains(&now) { 25 } else { 75 });
    }

    fn requests(&self, _: u64) -> Vec<LoadReq> {
        (0..self.count)
            .map(|i| LoadReq {
                id: usize::MAX,
                port: Port {
                    tier: 3,
                    ..port(0, self.start + i)
                },
                min_tier: 0,
                demand: 5,
            })
            .collect()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        [501, 650].into_iter().find(|&t| t > now)
    }

    fn step(&mut self, _: u64, granted: &[Power]) {
        assert_eq!(granted.len(), self.count as usize);
        *self.grants.write().unwrap() = granted.to_vec();
    }
}

fn single() -> Recipe {
    let mut r = stamp();
    r.inputs[0].1 = 1;
    r.outputs[0].1 = 1;
    r.modes[0].duration_ms = 500;
    r
}

fn orders(_: usize, m: &Machine) -> Option<(Recipe, u64)> {
    (m.input.count(ORE) != 0).then(|| (single(), 1))
}

struct Rig {
    f: Factory,
    links: Shared<LinkSet>,
    grants: [Shared<Vec<Power>>; 2],
}

fn rig() -> Rig {
    let mut f = factory(75);
    let mut manual = machine(3, 1, 0, 100);
    manual.insert(ORE, 1);
    manual.set_order(single(), 1, 0).unwrap();
    f.plant.add_machine(manual);
    let mut auto = machine(3, 3, 1, 100);
    auto.input.set_capacity(ORE, 1);
    let id = f.plant.add_machine(auto);
    let mut chest = Chest::new(1, 64);
    chest.give(Stack {
        item: ORE,
        count: 4,
    });
    let links = Arc::new(RwLock::new(LinkSet::new(
        vec![ItemLink {
            line: Line::new(vec![Segment::FAST]),
            pump: None,
            motor: None,
            src: Arc::new(RwLock::new(chest)),
            dst: f.machine_face(id, vec![PLATE]).unwrap(),
        }],
        vec![],
    )));
    let grants = std::array::from_fn(|_| Arc::new(RwLock::new(Vec::new())));
    f.plant.add_client(Box::new(Meter {
        start: 100,
        count: 2,
        grants: grants[0].clone(),
    }));
    f.plant.add_client(Box::new(SharedLinks(links.clone())));
    f.plant.add_client(Box::new(Meter {
        start: 200,
        count: 1,
        grants: grants[1].clone(),
    }));
    Rig { f, links, grants }
}

#[test]
fn simultaneous_arrival_completion_and_retries_match_at_every_cut() {
    let (mut reference, mut live, mut uncut) = (rig(), rig(), rig());
    for t in [0, 0, 499, 500, 500, 501, 650, 1_000, 1_149, 1_500] {
        reference.f.tick_with_orders(t, orders).unwrap();
        if t.saturating_sub(1) > live.f.plant.now_ms() {
            live.f
                .tick_scheduled(t - 1, &Reverse, orders, |_| {})
                .unwrap();
        }
        live.f.tick_scheduled(t, &Reverse, orders, |_| {}).unwrap();
        same(&reference.f, &live.f);
        // 休眠线读取前先补齐进度。
        for rig in [&reference, &live] {
            rig.links.write().unwrap().materialize();
        }
        assert_eq!(
            reference.links.read().unwrap().items[0].line.capture(),
            live.links.read().unwrap().items[0].line.capture()
        );
        for (expected, actual) in reference.grants.iter().zip(&live.grants) {
            assert_eq!(*expected.read().unwrap(), *actual.read().unwrap());
        }
        if t == 500 {
            // One input slot, four items in one packet. Each start frees
            // the slot for another delivery at the same game time.
            assert_eq!(live.f.plant.machine(0).output.count(PLATE), 1);
            assert_eq!(live.f.plant.machine(1).capture().batches.len(), 3);
            assert_eq!(live.f.plant.machine(1).input.count(ORE), 1);
            assert_eq!(live.links.read().unwrap().items[0].line.in_transit(), 0);
        }
        if t == 501 {
            // The first running batch has priority over both meters.
            assert_eq!(*live.grants[0].read().unwrap(), [5, 0]);
            assert_eq!(*live.grants[1].read().unwrap(), [0]);
        }
    }
    uncut
        .f
        .tick_scheduled(1_500, &Reverse, orders, |_| {})
        .unwrap();
    same(&reference.f, &uncut.f);
    assert_eq!(uncut.f.plant.machine(1).output.count(PLATE), 4);
}

#[test]
fn two_pages_fill_one_tank_before_the_fluid_line_starts_moving() {
    use mw_logistics::client::FluidLink;
    use mw_logistics::fluid::{FluidLine, FluidSegment};

    let mut pair = std::array::from_fn(|_| {
        let mut f = factory(50);
        for id in 0..=512 {
            let mut m = machine(3, 1, id, 100);
            if id == 0 || id == 512 {
                m = m.with_tanks(&[], &[1_000]);
                if id == 512 {
                    m.tanks_out[0] = f.machine_tank(0, true, 0).unwrap();
                }
                let mut r = single();
                r.inputs.clear();
                r.outputs.clear();
                r.fluids.outputs.push((1, 500));
                r.modes[0].duration_ms = 100;
                m.set_order(r, 1, 0).unwrap();
            } else if id == 1 {
                m = m.with_tanks(&[1_000], &[]);
            }
            f.plant.add_machine(m);
        }
        f.add_fluid_link(FluidLink {
            line: FluidLine::new(vec![FluidSegment::tier(0)]),
            src: f.machine_tank(0, true, 0).unwrap(),
            dst: f.machine_tank(1, false, 0).unwrap(),
        });
        f
    });
    let policy = |id: usize, m: &Machine| {
        (id == 1 && m.tanks_in[0].read().unwrap().amount() == 1_000).then(|| {
            let mut r = single();
            r.inputs.clear();
            r.fluids.inputs.push((1, 1_000));
            (r, 1)
        })
    };
    for t in [0, 99, 100, 149, 1_149] {
        check(&mut pair, t, policy).unwrap();
    }
    assert!(pair[1].plant.machine(1).capture().batches.is_empty());
    check(&mut pair, 1_150, policy).unwrap();
    assert_eq!(pair[1].plant.machine(1).capture().batches[0].progress_ms, 0);
    check(&mut pair, 1_650, policy).unwrap();
    assert_eq!(pair[1].plant.machine(1).output.count(PLATE), 1);
}

struct Arrival(Option<Shared<Machine>>);

impl PowerClient for Arrival {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }
    fn next_event_ms(&self, now: u64) -> Option<u64> {
        (now < 5).then_some(5)
    }
    fn step(&mut self, _: u64, _: &[Power]) {}
    fn deliver(&mut self, now: u64) {
        if now == 5 {
            if let Some(machine) = self.0.take() {
                machine.write().unwrap().insert(ORE, 1);
            }
        }
    }
}

#[test]
fn idle_rows_wake_on_strong_handle_delivery_and_next_player_edit() {
    let mut pair = std::array::from_fn(|_| {
        let mut f = factory(75);
        let id = f.plant.add_machine(machine(3, 1, 0, 100));
        f.plant.add_machine(machine(3, 1, 1, 100));
        let strong = f.plant.machine_handle(id).unwrap().upgrade();
        f.plant.add_client(Box::new(Arrival(strong)));
        f
    });
    check(&mut pair, 505, orders).unwrap();
    assert_eq!(pair[1].plant.machine(0).output.count(PLATE), 1);
    for f in &mut pair {
        f.plant.machine_mut(1).insert(ORE, 1);
    }
    check(&mut pair, 1005, orders).unwrap();
    assert_eq!(pair[1].plant.machine(1).output.count(PLATE), 1);
}
