//! 增量重扫与每次重扫全部管网逐步对照：两套相同的世界跑同一串随机操作，
//! 比较货物位置、箱罐存量、掉落物和全部存档字节。

use super::*;
use mw_logistics::Stack;
use mw_machine::{Dropped, Factory, MachineKind, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

mod cases;
use cases::plant_trees;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// 名字和放置权重。
const BLOCKS: [(&str, usize); 20] = [
    ("base:pipe_t0", 30),
    ("base:pipe_t3", 6),
    ("base:fluid_pipe_t0", 16),
    ("base:chest", 14),
    ("base:tank", 8),
    ("base:tank_t1", 2),
    ("base:press", 6),
    ("base:press_lit", 3),
    ("base:pipe_fork", 2),
    ("base:pipe_sorter", 3),
    ("base:pipe_filter", 2),
    ("base:pipe_limiter", 2),
    ("base:pipe_extractor", 3),
    ("base:pipe_check", 1),
    ("base:hand_crank", 1),
    ("base:clockwork_box", 2),
    ("base:small_driver", 1),
    ("base:transfer_node", 2),
    ("base:route_node", 2),
    ("base:stone", 3),
];

struct Site {
    ids: Vec<BlockId>,
    world: World,
    factory: Factory,
    conduits: Conduits,
    chests: Containers,
    pipes: Pipes,
    fluids: FluidPipes,
    away: Vec<(ChunkPos, Chunk)>,
    now: u64,
    dropped: Vec<Dropped>,
    /// 像单机客户端那样，不把没有设备的区块载入告诉管网。
    quiet: bool,
}

const WIDE: usize = 9;

fn cell(d: &mut Dice) -> BlockPos {
    // 跨过四个区块的交界。
    let at = |v: usize| v as i32 + 12;
    BlockPos::new(
        coord(at(d.roll(WIDE))),
        coord(d.roll(2) as i32 + 1),
        coord(at(d.roll(WIDE))),
    )
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        let ids: Vec<_> = BLOCKS
            .iter()
            .map(|(name, _)| reg.register(BlockDef::solid(name, 1)).unwrap())
            .collect();
        let grid = Grid::new(GridSpec {
            nodes: 0,
            links: vec![],
            sources: vec![],
            stores: vec![],
        });
        let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        let kind = MachineKind {
            tier: 0,
            slots: 1,
            width: 1,
            input_cap: 90,
            output_cap: 90,
            tanks_in: vec![3_000],
            tanks_out: vec![3_000],
        };
        factory.machines.register(ids[6], kind);
        factory.machines.alias(ids[6], ids[7]);
        let mut world = World::new();
        for (x, z) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
        }
        Self {
            world,
            conduits: Conduits::new(&reg),
            chests: Containers::new(&reg, 16),
            pipes: Pipes::new(&mut factory, 6),
            fluids: FluidPipes::new(&mut factory),
            ids,
            factory,
            away: Vec::new(),
            now: 0,
            dropped: Vec::new(),
            quiet: false,
        }
    }

    fn act(&mut self, d: &mut Dice) {
        let at = cell(d);
        let items: Vec<u32> = (0..d.roll(3)).map(|_| d.roll(6) as u32).collect();
        match d.roll(26) {
            0..=9 => {
                let mut pick = d.roll(BLOCKS.iter().map(|b| b.1).sum());
                let kind = BLOCKS.iter().position(|b| {
                    let hit = pick < b.1;
                    pick = pick.saturating_sub(b.1);
                    hit
                });
                self.world.set_block(at, self.ids[kind.unwrap()]);
            }
            10 | 11 => drop(self.world.set_block(at, AIR)),
            12..=15 => {
                if let Some(c) = self.chests.chest_at(&self.world, at) {
                    let item = d.roll(6) as u32;
                    let count = 1 + d.roll(30) as u32;
                    mw_logistics::store::ItemStore::give(
                        &mut *c.write().unwrap(),
                        Stack { item, count },
                    );
                }
            }
            16 | 17 => {
                if let Some(t) = self.chests.tanks().tank_at(&self.world, at) {
                    let _ = t.write().unwrap().fill(1 + d.roll(9) as u32 / 8, 2_500);
                }
            }
            18 => drop(self.pipes.set_filter(at, &items)),
            19 => drop(self.pipes.set_limit(at, d.roll(20) as u32)),
            20 => drop(self.pipes.set_list(at, d.roll(3) as u8, &items)),
            21 => {
                let tag = d.roll(2) as u16;
                let act = match d.roll(3) {
                    0 => LabelerAction::Network(at),
                    1 => LabelerAction::Line(vec![at, at.offset([1, 0, 0])]),
                    _ => LabelerAction::Cell(at),
                };
                self.conduits.label(&self.world, &act, tag);
            }
            22 => {
                let step = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]][d.roll(4)];
                self.conduits.set_arrow(&self.world, at, at.offset(step));
            }
            23 => drop(self.pipes.set_node_kits(at, d.roll(4) as u8)),
            24 => drop(self.pipes.actuate(at, self.now)),
            _ => match self.away.pop() {
                Some((pos, chunk)) => self.world.insert_chunk(pos, chunk),
                None => {
                    let pos = ChunkPos::new(coord(d.roll(2) as i32), 0, coord(d.roll(2) as i32));
                    let chunk = self.world.remove_chunk(pos).unwrap();
                    self.away.push((pos, chunk));
                }
            },
        }
    }

    // 与 `Industry::run_pipes` 同一次序。`full` 时每次都重扫全部。
    fn flush(&mut self, full: bool) {
        let events = self.world.drain_events();
        let events: Vec<_> = events
            .into_iter()
            .filter(|e| !self.quiet || !cases::is_terrain(&self.world, e))
            .collect();
        self.conduits.on_events(&self.world, &events);
        self.dropped
            .extend(self.chests.on_events(&self.world, &events));
        self.dropped
            .extend(self.factory.on_events(&self.world, &events));
        self.pipes.note(&self.world, &self.conduits, &events);
        self.fluids.note(&self.world, &self.conduits, &events);
        if let Some(scope) = self.conduits.take_changes() {
            self.pipes.mark(&scope);
            self.fluids.mark(&scope);
        }
        if full {
            self.pipes.rescan_all();
            self.fluids.rescan_all();
        }
        self.pipes.sync_drivers(&mut self.factory);
        let back = self
            .pipes
            .rebuild(&self.world, &self.conduits, &self.factory, &mut self.chests);
        self.dropped.extend(back);
        let back =
            self.fluids
                .rebuild(&self.world, &self.conduits, &self.factory, &mut self.chests);
        self.dropped.extend(back);
    }

    fn state(&self) -> String {
        let name = |i: u32| Some(format!("n{i}"));
        let p = &self.pipes;
        let chests: Vec<_> = self
            .chests
            .cached_chests()
            .iter()
            .map(|(at, c)| (*at, c.read().unwrap().slots().to_vec()))
            .collect();
        let tanks: Vec<_> = self
            .chests
            .tanks_ref()
            .all()
            .iter()
            .map(|(at, t)| (*at, t.read().unwrap().contents()))
            .collect();
        let machines: Vec<_> = self
            .factory
            .machines
            .positions()
            .into_iter()
            .map(|at| {
                let id = self.factory.machines.machine_at(at).unwrap();
                let m = self.factory.plant.machine(id);
                let stock: Vec<_> = m.input.stock().chain(m.output.stock()).collect();
                (at, stock, m.fluids())
            })
            .collect();
        let places = p.cargo_places(self.now);
        format!(
            "places {places:?} runs {} trees {} fluids {}\nitems {:?}\ntrees {:?}\nnodes {:?}\nflights {:?}\nroutes {:?}\n\
             drives {:?}\nfluid {:?}\nchests {chests:?}\ntanks {tanks:?}\nmachines {machines:?}\ndrops {:?}",
            p.run_count(),
            p.tree_count(),
            self.fluids.run_count(),
            p.save_transit(name).unwrap(),
            p.save_trees(name).unwrap(),
            p.save_nodes(),
            p.save_flights(name),
            p.save_routes(name),
            p.save_drives(),
            self.fluids.save_transit(name).unwrap(),
            self.dropped,
        )
    }
}

fn play(seed: u64, steps: usize, full: bool, mut see: impl FnMut(usize, &Site)) {
    let mut d = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut site = Site::new();
    site.quiet = seed % 4 < 2;
    // 一半种子从杂乱的方块开局，一半从规整的分叉管网开局，少受打扰。
    let messy = seed % 2 == 0;
    if messy {
        (0..160).for_each(|_| site.act(&mut d));
    } else {
        plant_trees(&mut site);
    }
    for step in 0..steps {
        let acts = if messy { 3 } else { 2 };
        (0..d.roll(acts)).for_each(|_| site.act(&mut d));
        site.flush(full);
        site.now += [16, 50, 100, 700][d.roll(4)];
        site.factory.tick_to(site.now).unwrap();
        see(step, &site);
    }
}

#[test]
fn rescanning_touched_nets_matches_rescanning_everything() {
    let mut built = [0; 3];
    for seed in 1..=60 {
        let mut full = Vec::new();
        play(seed, 120, true, |_, s| full.push(s.state()));
        play(seed, 120, false, |step, s| {
            assert_eq!(s.state(), full[step], "种子 {seed} 第 {step} 步");
            let counts = [
                s.pipes.run_count(),
                s.pipes.tree_count(),
                s.fluids.run_count(),
            ];
            for (sum, n) in built.iter_mut().zip(counts) {
                *sum += n;
            }
        });
    }
    // 三种管线都真的跑过，对照才有意义。
    assert!(built.iter().all(|&n| n > 500), "{built:?}");
}
