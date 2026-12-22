use mw_construct::{decode, encode, plan, BuildPlan, Queue, Site, Supply};
use mw_structure::{Blueprint, Cell, Facing, Slot, Telescope};
use mw_world::{BlockDef, BlockId, BlockPos, Registry, AIR};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct World {
    blocks: BTreeMap<BlockPos, BlockId>,
    unloaded: BTreeSet<BlockPos>,
    writes: usize,
}

impl Site for World {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        (!self.unloaded.contains(&pos)).then(|| *self.blocks.get(&pos).unwrap_or(&AIR))
    }
    fn replaceable(&self, id: BlockId) -> bool {
        id == AIR
    }
    fn place(&mut self, cells: &[(BlockPos, BlockId)]) {
        self.writes += cells.len();
        self.blocks.extend(cells.iter().copied());
    }
}

struct Stock(u32);

impl Supply for Stock {
    fn take(&mut self, _: BlockId, want: u32) -> u32 {
        let got = want.min(self.0);
        self.0 -= got;
        got
    }
}

fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

fn wall(n: i32) -> BuildPlan {
    BuildPlan::new((0..n).map(|x| (at(x, 0, 0), BlockId(1))))
}

fn registry() -> Registry {
    let mut r = Registry::new();
    for name in ["base:a", "base:b"] {
        r.register(BlockDef::solid(name, 0)).unwrap();
    }
    r
}

#[test]
fn plan_places_controller_rotates_and_repeats_segments() {
    let cell = |x, y| Cell {
        at: [x, y, 0],
        slot: Slot::Shell {
            allowed: vec![BlockId(2)],
            optional: false,
        },
    };
    let blueprint = Blueprint {
        id: "t".into(),
        controllers: vec![BlockId(1)],
        cells: vec![cell(1, -1)],
        telescope: Some(Telescope {
            step: [1, 0, 0],
            cells: vec![cell(2, 0)],
            tail: vec![cell(3, 0)],
            min: 1,
            max: 4,
        }),
    };
    let p = plan(&blueprint, at(10, 5, 10), Facing::East, 2, |_| {
        Some(BlockId(2))
    });
    let cells = p.cells();
    assert_eq!(cells[0], (at(10, 4, 11), BlockId(2)), "bottom layer first");
    assert!(cells.contains(&(at(10, 5, 10), BlockId(1))));
    assert!(
        cells.contains(&(at(10, 5, 15), BlockId(2))),
        "tail after two segments"
    );
    assert_eq!(cells.len(), 5);
    assert_eq!(
        plan(&blueprint, at(0, 0, 0), Facing::North, 0, |_| None)
            .cells()
            .len(),
        1
    );
}

#[test]
fn advance_respects_budget_and_finishes() {
    let (mut q, mut w) = (Queue::default(), World::default());
    let job = q.push(wall(10)).unwrap();
    assert_eq!(q.advance(job, &mut w, &mut Stock(100), 4).placed, 4);
    assert_eq!(q.status(job).unwrap().done, 4);
    q.set_paused(job, true);
    assert_eq!(q.advance(job, &mut w, &mut Stock(100), 100).placed, 0);
    q.set_paused(job, false);
    q.advance(job, &mut w, &mut Stock(100), 100);
    assert_eq!((w.writes, q.status(job)), (10, None));
}

#[test]
fn unloaded_blocked_and_missing_cells_wait() {
    let (mut q, mut w) = (Queue::default(), World::default());
    w.unloaded.insert(at(0, 0, 0));
    w.blocks.insert(at(1, 0, 0), BlockId(2));
    let job = q.push(wall(5)).unwrap();
    let mut stock = Stock(2);
    let r = q.advance(job, &mut w, &mut stock, 100);
    assert_eq!((r.placed, r.unloaded, r.blocked), (2, 1, 1));
    assert_eq!(r.missing[&BlockId(1)], 1);
    assert_eq!(q.status(job).unwrap().remaining[&BlockId(1)], 3);
    w.unloaded.clear();
    w.blocks.remove(&at(1, 0, 0));
    q.advance(job, &mut w, &mut Stock(3), 100);
    assert_eq!((w.writes, q.status(job)), (5, None));
}

#[test]
fn claims_hold_material_until_placed_or_returned() {
    let (mut q, mut w) = (Queue::default(), World::default());
    let job = q.push(wall(6)).unwrap();
    let mut stock = Stock(6);
    let a = q.claim(job, &w, &mut stock, 100, 2).0.unwrap();
    let b = q.claim(job, &w, &mut stock, 100, 2).0.unwrap();
    assert_eq!((stock.0, q.status(job).unwrap().claimed), (2, 4));
    assert_eq!(q.release(job, a.id)[&BlockId(1)], 2);
    w.blocks.insert(b.cells[0].0, BlockId(2));
    assert_eq!(q.finish(job, b.id, &mut w)[&BlockId(1)], 1);
    assert_eq!(q.status(job).unwrap().done, 1);
    q.claim(job, &w, &mut Stock(9), 100, 3);
    assert_eq!(q.cancel(job)[&BlockId(1)], 3);
    assert_eq!(q.jobs().count(), 0);
}

#[test]
fn save_keeps_progress_and_claims() {
    let reg = registry();
    let (mut q, w) = (Queue::default(), World::default());
    let job = q.push(wall(8)).unwrap();
    q.claim(job, &w, &mut Stock(9), 100, 3);
    q.set_paused(job, true);
    let data = encode(&q, &reg);
    assert_eq!(decode(&data, &reg).unwrap(), q);
    assert!(decode(&data[..data.len() - 1], &reg).is_err());
    assert!(decode(&data, &Registry::new()).is_err());
}

#[test]
fn a_hundred_thousand_cells_stay_within_budget() {
    let cells = (0..100_000).map(|n| (at(n % 50, n / 2500, n / 50 % 50), BlockId(1)));
    let (mut q, mut w) = (Queue::default(), World::default());
    let job = q.push(BuildPlan::new(cells)).unwrap();
    let r = q.advance(job, &mut w, &mut Stock(u32::MAX), 2000);
    assert_eq!((r.placed, w.writes), (2000, 2000));
}

#[test]
fn hollows_cost_no_material() {
    let (mut q, mut w) = (Queue::default(), World::default());
    w.unloaded.insert(at(9, 0, 0));
    let cells = [(at(0, 0, 0), BlockId(1)), (at(1, 0, 0), AIR)];
    // 空气格原来放着能盖掉的东西才要动手；这里本来就空着，直接算完成。
    let job = q.push(BuildPlan::new(cells)).unwrap();
    let r = q.advance(job, &mut w, &mut Stock(0), 10);
    assert_eq!((r.placed, r.missing[&BlockId(1)]), (1, 1));
    assert!(!r.missing.contains_key(&AIR));
}

/// 厂房只占空地和天然地面：1 号当天然的土，2 号当玩家的方块。
#[test]
fn a_hall_spares_what_is_already_there() {
    let reg = registry();
    let id = |name| mw_world::BlockRegistry::lookup(&reg, name).unwrap();
    let (soil, wall) = (id("base:a"), id("base:b"));
    let now = |p: BlockPos| match p.x {
        0 | 1 => Some(soil),
        2 | 3 => Some(wall),
        4 | 5 => Some(AIR),
        _ => None,
    };
    let hall = (0..8).map(|x| (at(x, 0, 0), if x % 2 == 0 { wall } else { AIR }));
    let device = BuildPlan::new([(at(4, 0, 0), soil)]);
    let plan = device.with_hall(hall, now, &reg, |name| name == "base:a");
    let want = [
        (at(0, 0, 0), wall), // 土上直接盖
        (at(1, 0, 0), AIR),  // 土挖掉
        (at(4, 0, 0), soil), // 设备优先
        (at(6, 0, 0), wall), // 没载入，留着以后放
    ];
    assert_eq!(plan.cells(), want);
}
