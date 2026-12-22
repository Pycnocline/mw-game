//! 一间小厂房与它的宿主替身。
#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};

use mw_machine::{FluidIo, Mode, Recipe};
use mw_mod_plant::{Catalog, DeviceSpec, HallIo, Part, PlantSite, PortKind};
use mw_plant_hall::{Capability, HallType};
use mw_plant_line::Res;
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, WorldEvent, AIR};

pub const WALL: BlockId = BlockId(1);
pub const DOOR_SHUT: BlockId = BlockId(2);
pub const DOOR_OPEN: BlockId = BlockId(3);
pub const TERMINAL: BlockId = BlockId(4);
pub const FILTER: BlockId = BlockId(5);
pub const IN: BlockId = BlockId(6);
pub const OUT: BlockId = BlockId(7);
pub const POWER: BlockId = BlockId(8);
pub const TOOL: BlockId = BlockId(9);

pub fn catalog() -> Catalog {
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

/// 方块表，加上没载入的区块。
#[derive(Default)]
pub struct Grid(pub HashMap<BlockPos, BlockId>, pub Vec<ChunkPos>);

impl BlockAccess for Grid {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let here = !self.1.contains(&pos.chunk());
        here.then(|| self.0.get(&pos).copied().unwrap_or(AIR))
    }
}

impl Grid {
    pub fn set(&mut self, site: &mut PlantSite, pos: BlockPos, new: BlockId) -> usize {
        let old = self.0.insert(pos, new).unwrap_or(AIR);
        let event = WorldEvent::BlockChanged { pos, old, new };
        site.on_events(self, &[event]).len()
    }
}

#[derive(Default)]
pub struct Io {
    pub stock: u64,
    pub got: BTreeMap<Res, u64>,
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

pub fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

pub const TERM: BlockPos = BlockPos::new(0, 0, 0);

/// 内部 5×3×5（75 格），两台设备，过滤风量 75：每秒 1 点、上限 100。
pub fn built() -> (Grid, PlantSite) {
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

pub fn run(world: &Grid, site: &mut PlantSite, io: &mut Io, ms: u64) {
    for _ in 0..ms / 50 {
        site.recheck(world);
        site.run(50, |_| 5, io);
    }
}
