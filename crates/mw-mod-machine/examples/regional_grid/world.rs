//! 五个工场使用相同的机器数量、单槽功率、初始库存和订单。
use mw_machine::{register_machine_blocks, Inventory, Machine, Mode, Recipe, RegionalFreight};
use mw_mod_machine::Workshop;
use mw_power::{Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use mw_runtime::SimPool;
use mw_world::Registry;

pub const COUNT: usize = 100_000;
pub const WATTS: u64 = 10;
pub const FULL: u64 = COUNT as u64 * WATTS;
pub const STOCK: u32 = 256;
pub const CASES: [&str; 5] = ["center", "trunk", "ring", "freight", "rewire"];
const N: usize = 1000;

pub struct World {
    pub shop: Workshop,
    pub cargo: Option<RegionalFreight>,
    pub output: u32,
    pub power: u64,
    pub expected: u64,
    pub ring: bool,
    pub edit: bool,
    cut: Option<(usize, Link)>,
    seed: u64,
}

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        tier: 7,
        width: 255,
        seq,
    }
}

fn edge(a: usize, b: usize, capacity: u64) -> Link {
    Link {
        a,
        b,
        capacity,
        kind: LinkKind::Cable { rated_tier: 7 },
    }
}

fn network(case: &str, ring: bool) -> Grid {
    let (nodes, links) = if ring {
        (N, (0..N).map(|i| edge(i, (i + 1) % N, 2 * FULL)).collect())
    } else if case == "center" {
        (COUNT + 1, (1..=COUNT).map(|i| edge(0, i, WATTS)).collect())
    } else {
        // 10 条干线，每条下挂 10 个分区，每区 10 条支路，每支路接 100 台。
        let links = (1..=10)
            .map(|i| edge(0, i, FULL / 10))
            .chain((0..100).map(|i| edge(1 + i / 10, 11 + i, FULL / 100)))
            .chain((0..N).map(|i| edge(11 + i / 10, 111 + i, FULL / N as u64)))
            .collect();
        (1111, links)
    };
    let n = if ring { 8 } else { 1 };
    let sources = (0..n)
        .map(|i| Source {
            port: port(i * (N / n), i as u32),
            kind: SourceKind::Free,
            priority: i as u8,
            max_output: FULL / n as u64,
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores: vec![],
    });
    for i in 0..n {
        grid.set_free_output(i, FULL / n as u64);
    }
    grid
}

pub fn duration(id: usize, ring: bool) -> u64 {
    if ring {
        360
    } else {
        [180, 240, 360, 460, 580][id % 5]
    }
}

impl World {
    pub fn build(case: &str) -> Self {
        let ring = matches!(case, "ring" | "rewire");
        let mut blocks = Registry::new();
        register_machine_blocks(&mut blocks).unwrap();
        let mut shop = Workshop::new(&blocks).unwrap();
        let plant = &mut shop.factory.plant;
        *plant.grid_mut() = network(case, ring);
        // 交接场景在两个独立料仓之间循环加工同一物料。其他场景为 1 进 2 出。
        let output = if case == "freight" { 1 } else { 2 };
        for id in 0..COUNT {
            let node = if ring {
                id / 100
            } else if case == "center" {
                id + 1
            } else {
                111 + id / 100
            };
            let mut m = Machine::new(
                7,
                1,
                port(node, 8 + id as u32),
                Inventory::new(1024),
                Inventory::new(1024),
            );
            m.input.insert(1, STOCK);
            let recipe = Recipe {
                id: 1 + (id % 5) as u32,
                inputs: vec![(1, 1)],
                outputs: vec![(output, 1)],
                min_tier: 0,
                fluids: Default::default(),
                modes: vec![Mode {
                    duration_ms: duration(id, ring),
                    power: WATTS,
                }],
            };
            m.set_order(recipe, STOCK.into(), 0).unwrap();
            plant.add_machine(m);
        }
        let cargo = (case == "freight").then(|| {
            let mut f = RegionalFreight::new(plant, 100, 1).unwrap();
            for zone in 0..100 {
                let id = zone * 1000;
                f.connect(id, (id + 1000) % COUNT, 1, 2).unwrap();
            }
            f
        });
        Self {
            shop,
            cargo,
            output,
            power: FULL,
            expected: 0,
            ring,
            edit: case == "rewire",
            cut: None,
            seed: 1439,
        }
    }

    pub fn step(&mut self, frame: u64, hz: u64, pool: Option<&SimPool>) {
        let target = (frame + 1) * 1000 / hz;
        let dt = target - self.shop.now_ms();
        let plant = &mut self.shop.factory.plant;
        if self.edit && frame > 0 {
            if let Some((id, cable)) = self.cut.take() {
                plant.insert_cable(id, cable).unwrap();
            } else {
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 7;
                self.seed ^= self.seed << 17;
                let id = (self.seed % N as u64) as usize;
                self.cut = Some((id, plant.remove_cable(id).unwrap()));
            }
        }
        if let Some(cargo) = &mut self.cargo {
            let quarter = frame / (hz / 4);
            let power = FULL * [75, 90, 80, 85][quarter as usize % 4] / 100;
            if self.power != power {
                plant.grid_mut().set_free_output(0, power);
                self.power = power;
            }
            self.shop.advance_regions(dt, pool, cargo).unwrap();
        } else {
            self.shop.advance_scheduled(dt, pool, |_| {}).unwrap();
        }
        self.expected += dt * self.power;
    }
}
