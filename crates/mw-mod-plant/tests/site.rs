//! 从放下终端到出货的整条路径；预期值按条件表手算。

use std::collections::{BTreeMap, HashMap};

use mw_machine::{FluidIo, Mode, Recipe};
use mw_mod_plant::{Catalog, DeviceSpec, HallIo, Part, PlantSite, PortKind};
use mw_plant_hall::{Capability, HallType};
use mw_plant_line::Res;
use mw_world::{BlockAccess, BlockId, BlockPos, WorldEvent, AIR};

const WALL: BlockId = BlockId(1);
const DOOR_SHUT: BlockId = BlockId(2);
const DOOR_OPEN: BlockId = BlockId(3);
const TERMINAL: BlockId = BlockId(4);
const FILTER: BlockId = BlockId(5);
const IN: BlockId = BlockId(6);
const OUT: BlockId = BlockId(7);
const POWER: BlockId = BlockId(8);
const TOOL: BlockId = BlockId(9);

fn catalog() -> Catalog {
    let parts = [
        (WALL, Part::Wall),
        (DOOR_SHUT, Part::Door { open: false }),
        (DOOR_OPEN, Part::Door { open: true }),
        (TERMINAL, Part::Terminal(0)),
        (
            FILTER,
            Part::Provider {
                capability: Capability::Filter(3),
                amount: 75,
                shell: true,
            },
        ),
        (IN, Part::Port(PortKind::In)),
        (OUT, Part::Port(PortKind::Out)),
        (POWER, Part::Port(PortKind::Power)),
        (TOOL, Part::Device(0)),
    ];
    Catalog {
        parts: parts.into_iter().collect(),
        halls: vec![HallType {
            name: "wafer".into(),
            min_cleanliness: 90,
            needs: Vec::new(),
        }],
        devices: vec![DeviceSpec {
            model: "etcher".into(),
            recipe: Recipe {
                id: 1,
                min_tier: 1,
                inputs: vec![(10, 1)],
                outputs: vec![(20, 8)],
                fluids: FluidIo::default(),
                modes: vec![Mode {
                    duration_ms: 4000,
                    power: 2,
                }],
            },
            graded: true,
        }],
    }
}

#[derive(Default)]
struct Grid(HashMap<BlockPos, BlockId>);

impl BlockAccess for Grid {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.0.get(&pos).copied().unwrap_or(AIR))
    }
}

impl Grid {
    fn set(&mut self, site: &mut PlantSite, pos: BlockPos, new: BlockId) -> usize {
        let old = self.0.insert(pos, new).unwrap_or(AIR);
        let event = WorldEvent::BlockChanged { pos, old, new };
        site.on_events(self, &[event]).len()
    }
}

#[derive(Default)]
struct Io {
    stock: u64,
    got: BTreeMap<Res, u64>,
}

impl HallIo for Io {
    fn pull(&mut self, _port: BlockPos, max: u64) -> Vec<(Res, u64)> {
        let n = self.stock.min(max);
        self.stock -= n;
        vec![(Res::Item(10), n)]
    }
    fn push(&mut self, _port: BlockPos, res: Res, n: u64) -> u64 {
        *self.got.entry(res).or_default() += n;
        n
    }
}

fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

const TERM: BlockPos = BlockPos::new(0, 0, 0);

/// 内部 5×3×5（75 格），两台设备，过滤风量 75：每秒 1 点、上限 100。
fn built() -> (Grid, PlantSite) {
    let mut world = Grid::default();
    for x in -1..=5 {
        for y in -1..=3 {
            for z in -1..=5 {
                if x == -1 || x == 5 || y == -1 || y == 3 || z == -1 || z == 5 {
                    world.0.insert(p(x, y, z), WALL);
                }
            }
        }
    }
    let mut site = PlantSite::new(catalog());
    for (pos, block) in [
        (p(2, -1, 2), FILTER),
        (p(-1, 0, 0), IN),
        (p(5, 0, 0), OUT),
        (p(-1, 0, 4), POWER),
        (p(5, 0, 2), DOOR_SHUT),
        (p(2, 0, 1), TOOL),
        (p(2, 0, 3), TOOL),
        (TERM, TERMINAL),
    ] {
        world.set(&mut site, pos, block);
    }
    (world, site)
}

fn run(world: &Grid, site: &mut PlantSite, io: &mut Io, ms: u64) {
    for _ in 0..ms / 50 {
        site.recheck(world);
        site.run(50, |_| 5, io);
    }
}

#[test]
fn fills_up_then_produces_and_reacts_to_doors_and_holes() {
    let (mut world, mut site) = built();
    let mut io = Io::default();
    run(&world, &mut site, &mut io, 50);
    let view = site.view(TERM).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!((view.devices, view.demand, view.required), (2, 5, 90));
    assert_eq!(site.power_ports(TERM), [p(-1, 0, 4)]);

    io.stock = 2;
    run(&world, &mut site, &mut io, 89_000);
    assert_eq!((site.view(TERM).unwrap().busy, io.got.len()), (0, 0));
    run(&world, &mut site, &mut io, 6_000);
    // 90% 开工，每批 6 片，两批。
    assert_eq!(io.got.get(&Res::Item(20)), Some(&12));

    world.set(&mut site, p(5, 0, 2), DOOR_OPEN);
    assert_eq!(site.view(TERM).unwrap().cleanliness, 70);
    world.set(&mut site, p(5, 0, 2), DOOR_SHUT);
    assert!(!site.view(TERM).unwrap().checking);

    world.set(&mut site, p(5, 1, 1), AIR);
    run(&world, &mut site, &mut io, 50);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.cleanliness), (false, 0));
    assert_eq!(view.gaps, [p(5, 1, 1)]);
}

#[test]
fn save_and_load_continue_without_rescanning() {
    let (world, mut site) = built();
    let mut io = Io {
        stock: 6,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 97_000);
    assert!(site.view(TERM).unwrap().busy > 0);
    let bytes = site.save();

    let mut loaded = PlantSite::new(catalog());
    loaded.load(&bytes).unwrap();
    let event = WorldEvent::BlockChanged {
        pos: TERM,
        old: AIR,
        new: TERMINAL,
    };
    loaded.on_events(&world, &[event]);
    let view = loaded.view(TERM).unwrap();
    assert!(view.formed && !view.checking);
    assert_eq!(view.busy, site.view(TERM).unwrap().busy);
    assert_eq!(loaded.save(), bytes);

    let mut other = Io::default();
    run(&world, &mut site, &mut io, 20_000);
    run(&world, &mut loaded, &mut other, 20_000);
    assert_eq!(loaded.save(), site.save());
    assert!(loaded.load(&[0]).is_err());
}

#[test]
fn removing_the_terminal_returns_the_stock() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 9,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 92_000);
    let old = world.0.insert(TERM, AIR).unwrap();
    let event = WorldEvent::BlockChanged {
        pos: TERM,
        old,
        new: AIR,
    };
    let gone = site.on_events(&world, &[event]);
    let back: u64 = gone[0].1.get(&Res::Item(10)).copied().unwrap_or(0);
    let made = io.got.get(&Res::Item(20)).copied().unwrap_or(0)
        + gone[0].1.get(&Res::Item(20)).copied().unwrap_or(0);
    // 90% 起每批 6 片。
    assert_eq!(back + made / 6, 9);
    assert_eq!(site.view(TERM), None);
}
