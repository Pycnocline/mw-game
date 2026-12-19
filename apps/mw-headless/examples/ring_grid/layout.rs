//! 按编号依次连成闭环。手算每条边的负载，独立核验冷步、拆线与恢复。
use super::incremental;
use mw_machine::{Inventory, Machine, Mode, Plant, ProductionRow, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind, Wait};

const POWER: u64 = 20;
const FUEL: u64 = 2_000_000_000_000;
const BATCH_MS: u64 = 1_000;
const ORDERS: u64 = 256;

pub(crate) struct Layout {
    machines: usize,
    nodes: usize,
    powered: usize,
}

fn stock(id: usize) -> u32 {
    2 * ORDERS as u32 + (id % 79) as u32
}

impl Layout {
    pub(crate) fn new(machines: usize, nodes: usize, limited: bool) -> Self {
        assert!((3..=250_000).contains(&machines));
        assert!((3..=machines).contains(&nodes));
        Self {
            machines,
            nodes,
            powered: if limited { machines * 3 / 4 } else { machines },
        }
    }

    fn cable(&self, i: usize) -> Link {
        Link {
            a: i,
            b: (i + 1) % self.nodes,
            capacity: self.machines as u64 * POWER,
            kind: LinkKind::Cable { rated_tier: 7 },
        }
    }

    pub(crate) fn build(&self) -> Plant {
        let source = Source {
            port: Port {
                node: 0,
                tier: 7,
                width: 255,
                seq: 0,
            },
            kind: SourceKind::Fuel,
            priority: 0,
            max_output: self.powered as u64 * POWER,
        };
        let mut grid = Grid::new(GridSpec {
            nodes: self.nodes,
            links: (0..self.nodes).map(|i| self.cable(i)).collect(),
            sources: vec![source],
            stores: vec![],
        });
        grid.add_fuel(0, FUEL);
        let mut plant = Plant::new(grid, Box::new(FlowAllocator));
        let recipe = Recipe {
            id: 1,
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: BATCH_MS,
                power: POWER,
            }],
        };
        for id in 0..self.machines {
            let port = Port {
                node: id % self.nodes,
                tier: 7,
                width: 1,
                seq: id as u32 + 1,
            };
            let mut m = Machine::new(7, 1, port, Inventory::new(600), Inventory::new(600));
            m.input.insert(1, stock(id));
            m.set_order(recipe.clone(), ORDERS, 0).unwrap();
            assert_eq!(plant.add_machine(m), id);
        }
        plant
    }

    // 每轮从电源旁开始，后续切口依确定的低差异序列散布于整个环。
    pub(crate) fn index(&self, turn: usize) -> usize {
        let fraction = (turn as u32).wrapping_mul(0x9e37_79b9);
        ((u64::from(fraction) * self.nodes as u64) >> 32) as usize
    }

    pub(crate) fn edit(&self, plant: &mut Plant, index: usize, remove: bool, rebuild: bool) {
        let cable = self.cable(index);
        if !rebuild {
            incremental::edit(plant, index, cable, remove);
            return;
        }
        let mut links = Vec::with_capacity(self.nodes);
        links.extend_from_slice(&plant.grid().spec().links);
        if remove {
            assert_eq!(links.remove(index), cable);
        } else {
            links.insert(index, cable);
        }
        plant.grid_mut().set_network(self.nodes, links);
    }

    // 前 k 个节点上共有多少台机器获电。限供时只给安装顺序的前缀供电。
    fn prefix(&self, k: usize) -> usize {
        self.powered / self.nodes * k + (self.powered % self.nodes).min(k)
    }

    pub(crate) fn verify(
        &self,
        plant: &Plant,
        rows: &[ProductionRow],
        now: u64,
        cut: Option<usize>,
    ) {
        let flows = plant.flows();
        let total = self.powered as u64 * POWER;
        assert_eq!(plant.now_ms(), now);
        assert_eq!(flows.source_out, [total]);
        assert_eq!(plant.grid().fuel(0), FUEL - total * now);
        assert_eq!(flows.loads.len(), self.machines);
        assert_eq!(rows.len(), self.machines);
        for (i, (row, load)) in rows.iter().zip(&flows.loads).enumerate() {
            let on = i < self.powered;
            let done = u64::from(on) * (now / BATCH_MS);
            let started = done + u64::from(on);
            assert_eq!((row.id, load.id), (i, i));
            assert_eq!(load.wait, if on { Wait::None } else { Wait::SourceShort });
            assert_eq!(load.granted, POWER * u64::from(on));
            assert_eq!(row.energy_used, now * load.granted);
            assert_eq!(row.next_seq, started);
            assert_eq!(row.remaining_batches, ORDERS - started);
            assert_eq!(row.input, stock(i) - 2 * started as u32);
            assert_eq!(row.output, done as u32);
        }
        // 切口两侧的负载沿各自唯一通路回到节点 0。闭环时按最短路，
        // 偶数环正对面的节点优先走编号较小的入边，等效切口为 N/2。
        let split = self.prefix(cut.unwrap_or(self.nodes / 2) + 1);
        let links = &plant.grid().spec().links;
        assert_eq!(links.len(), self.nodes - usize::from(cut.is_some()));
        assert_eq!(flows.link_used.len(), links.len());
        for (i, (link, &used)) in links.iter().zip(&flows.link_used).enumerate() {
            let original = i + usize::from(cut.is_some_and(|k| i >= k));
            assert_eq!(*link, self.cable(original));
            let consumers = split.abs_diff(self.prefix(original + 1));
            assert_eq!(used, consumers as u64 * POWER, "edge {original}");
        }
    }
}
