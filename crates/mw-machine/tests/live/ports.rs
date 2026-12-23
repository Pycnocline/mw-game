//! 物流端口的副本只随库存变过的机器更新。每次推进后逐台核对副本与机器一致，
//! 并与逐台全查的推进方式对照。
use super::super::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;

const ROWS: usize = 300;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }
}

fn choose(id: usize, m: &Machine) -> Option<(Recipe, u64)> {
    let mut r = stamp();
    r.inputs[0].1 = 2;
    r.outputs[0].1 = 1;
    r.modes[0].duration_ms = 40 + id as u64 % 170;
    (m.input.count(ORE) >= 2).then_some((r, 2))
}

type Wiring = fn(Vec<ItemLink>, Vec<FluidLink>) -> LinkSet;

struct Rig {
    f: Factory,
    faces: Vec<Shared<dyn ItemStore>>,
    sinks: Vec<Shared<Chest>>,
    /// 留在外面的裸句柄，持有者随时可写且不通知任何人。
    raw: Vec<Shared<Machine>>,
}

/// 每台机器一条进料线、一条出货线。`links` 是装线的办法，没有时端口在，但没有任何外接用电器。
fn rig(links: Option<Wiring>) -> Rig {
    let mut f = factory(9_000);
    let (mut faces, mut sinks, mut lines) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..ROWS {
        let mut m = machine(3, 2, row as u32, 40);
        m.insert(ORE, 6);
        let id = f.plant.add_machine(m);
        let face = f.machine_face_range(id, 5).unwrap();
        let mut ore = Chest::new(8, 64);
        ore.give(Stack {
            item: ORE,
            count: 30 + row as u32 % 50,
        });
        let sink = Arc::new(RwLock::new(Chest::new(2, 16)));
        let line = |src, dst| ItemLink {
            line: Line::new(vec![Segment::FAST; 1 + row % 3]),
            pump: None,
            motor: None,
            src,
            dst,
        };
        lines.push(line(Arc::new(RwLock::new(ore)), face.clone()));
        lines.push(line(face.clone(), sink.clone()));
        faces.push(face);
        sinks.push(sink);
    }
    if let Some(links) = links {
        let set = Arc::new(RwLock::new(links(lines, vec![])));
        f.plant.add_client(Box::new(SharedLinks(set)));
    }
    Rig {
        f,
        faces,
        sinks,
        raw: Vec::new(),
    }
}

fn check_mirrors(rig: &Rig, gone: &[usize]) {
    for (id, face) in rig.faces.iter().enumerate() {
        let face = face.read().unwrap();
        if gone.contains(&id) {
            assert_eq!(face.held(ORE), None);
            continue;
        }
        let m = rig.f.plant.machine(id);
        let t = rig.f.plant.now_ms();
        assert_eq!(face.held(ORE), Some(m.input.count(ORE)), "进料 {id} t={t}");
        assert_eq!(
            face.takeable(PLATE),
            Some(m.output.count(PLATE)),
            "产物 {id} t={t}"
        );
    }
}

#[test]
fn mirrors_follow_every_machine_through_edits_removals_and_raw_writes() {
    for seed in 1..=2u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut pair = [rig(Some(LinkSet::polling)), rig(Some(LinkSet::new))];
        let policy: Arc<OrderSelector> = Arc::new(choose);
        let (mut t, mut gone) = (0, Vec::new());
        for step in 0..30 {
            let (kind, id) = (rng.below(8), rng.below(ROWS as u64) as usize);
            let supply = [9_000, 2_500, 700][rng.below(3) as usize];
            for rig in &mut pair {
                if gone.contains(&id) {
                    continue;
                }
                match kind {
                    0 => {
                        rig.f.plant.machine_mut(id).output.extract(PLATE, 3);
                    }
                    1 => {
                        rig.f.plant.machine_mut(id).input.insert(ORE, 7);
                    }
                    2 => {
                        let cell = rig.f.plant.machine_handle(id).unwrap();
                        rig.raw.push(cell.upgrade().unwrap());
                    }
                    3 => drop(rig.f.plant.remove_machine(id)),
                    4 => rig.f.plant.grid_mut().set_free_output(0, supply),
                    _ => {}
                }
                for cell in &rig.raw {
                    cell.write().unwrap().output.extract(PLATE, 1);
                }
            }
            if kind == 3 && !gone.contains(&id) {
                gone.push(id);
            }
            t += [0, 1, 50, 50, 50, 333][rng.below(6) as usize];
            let [reference, live] = &mut pair;
            reference.f.tick_with_orders(t, choose).unwrap();
            if step % 17 == 16 {
                live.f.tick_with_orders(t, choose).unwrap();
            } else {
                live.f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap();
            }
            for rig in [&*reference, &*live] {
                check_mirrors(rig, &gone);
            }
            for id in (0..ROWS).filter(|id| !gone.contains(id)) {
                assert_eq!(
                    *reference.f.plant.machine(id),
                    *live.f.plant.machine(id),
                    "种子 {seed} 机器 {id} t={t}"
                );
            }
            for (a, b) in reference.sinks.iter().zip(&live.sinks) {
                assert_eq!(*a.read().unwrap(), *b.read().unwrap(), "种子 {seed} t={t}");
            }
        }
        let made: u32 = pair[1]
            .sinks
            .iter()
            .map(|s| s.read().unwrap().count_of(PLATE))
            .sum();
        assert!(made > 200, "{made}");
    }
}

#[test]
fn ports_without_lines_stay_current_and_join_later() {
    let mut rig = rig(None);
    let policy: Arc<OrderSelector> = Arc::new(choose);
    for t in [0, 60, 200, 900] {
        rig.f.tick_indexed(t, &Reverse, &policy, |_| {}).unwrap();
        check_mirrors(&rig, &[]);
    }
    let set = LinkSet::new(
        vec![ItemLink {
            line: Line::new(vec![Segment::FAST]),
            pump: None,
            motor: None,
            src: rig.faces[3].clone(),
            dst: rig.sinks[3].clone(),
        }],
        vec![],
    );
    let made = rig.f.plant.machine(3).output.count(PLATE);
    assert!(made > 0);
    rig.f
        .plant
        .add_client(Box::new(SharedLinks(Arc::new(RwLock::new(set)))));
    rig.f
        .tick_indexed(3_000, &Reverse, &policy, |_| {})
        .unwrap();
    assert_eq!(rig.sinks[3].read().unwrap().count_of(PLATE), made);
}

/// 连续窗口里定时货运直接改机器库存，不经过端口。退出窗口后副本要跟上，
/// 否则管线会照旧副本发出已经运走的货。
#[test]
fn freight_inside_a_window_does_not_leave_goods_in_the_mirror() {
    const N: usize = 1_057;
    let port = |seq: usize, node| Port {
        node,
        tier: 7,
        width: 1,
        seq: seq as u32,
    };
    let full = N as Power * 20;
    let mut grid = Grid::new(GridSpec {
        nodes: 12,
        links: (1..12)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: 2_001,
            })
            .collect(),
        sources: vec![Source {
            port: port(0, 0),
            ..source(full)
        }],
        stores: vec![],
    });
    grid.set_free_output(0, full);
    let mut f = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
    for id in 0..N {
        let stock = || Inventory::new(10_000);
        let mut m = Machine::new(7, 1, port(id + 1, 1 + id % 11), stock(), stock());
        m.input.insert(ORE, 5_000);
        let mut r = stamp();
        r.modes[0].duration_ms = [1_100, 1_700, 2_300][id % 3];
        m.set_order(r, 100, 0).unwrap();
        f.plant.add_machine(m);
    }
    let policy: Arc<OrderSelector> = Arc::new(|_, _| None);
    let mut cargo = RegionalFreight::new(&f.plant, 1_200, 100).unwrap();
    cargo.connect(0, 3, PLATE, 1).unwrap();
    f.tick_indexed(1_200, &Reverse, &policy, |_| {}).unwrap();
    assert!(f.plant.district_stats().is_some(), "没有进入连续窗口");
    let face = f.machine_face_range(0, 5).unwrap();
    assert_eq!(face.read().unwrap().takeable(PLATE), Some(100));
    cargo.exchange(&mut f.plant).unwrap();
    assert_eq!(f.plant.machine(0).output.count(PLATE), 0);

    let sink = Arc::new(RwLock::new(Chest::new(16, 64)));
    let set = LinkSet::new(
        vec![ItemLink {
            line: Line::new(vec![Segment::FAST]),
            pump: None,
            motor: None,
            src: face,
            dst: sink.clone(),
        }],
        vec![],
    );
    let set = Arc::new(RwLock::new(set));
    f.plant.add_client(Box::new(SharedLinks(set)));
    f.tick_indexed(2_100, &Reverse, &policy, |_| {}).unwrap();
    assert_eq!(sink.read().unwrap().count_of(PLATE), 0);
}
