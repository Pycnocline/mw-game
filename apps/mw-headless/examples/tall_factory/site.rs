//! 一张跨层、跨区块电网。每个供电分区抽象为一条支线，不创建空气体素或逐格电缆。
use crate::production_read::mix;
use mw_machine::{Inventory, Machine, Mode, Plant, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use mw_world::{BlockPos, ChunkPos};

pub(crate) const COUNT: usize = 100_000;
pub(crate) const TARGET: u64 = 25_500;
const FUEL: u64 = 150_000_000_000;
const POWER: u64 = 20;
const BRANCHES: usize = 100;

// 每个 128×128×64 的供电分区中均匀放 10×10×10 台机器，两端均有设备。
fn axis(i: usize, size: i32) -> i32 {
    (i / 10) as i32 * size + (i % 10) as i32 * (size - 1) / 9
}

// 先铺一层中的水平行，再逐层向上施工。编号顺序决定供电优先级。
fn position(id: usize) -> BlockPos {
    BlockPos::new(
        axis(id % 50, 128) - 320,
        axis(id / 2_000, 64) - 64,
        axis(id / 50 % 40, 128) - 256,
    )
}

// 每层 5×4 个分区，上下 5 层。每条支线横跨 8×8×4 个三维区块。
fn branch(chunk: ChunkPos) -> usize {
    let x = (chunk.x + 20) / 8;
    let z = (chunk.z + 16) / 8;
    let y = (chunk.y + 4) / 4;
    (y * 20 + z * 5 + x) as usize
}

fn initial_input(id: usize) -> u32 {
    // 让机器的读数随位置而变，避免错序后所有机器的摘要仍相同。
    120 + (id % 79) as u32
}

fn grid(powered: usize) -> Grid {
    let source = Source {
        port: Port {
            node: 0,
            tier: 7,
            width: 100,
            seq: 0,
        },
        priority: 0,
        max_output: powered as u64 * POWER,
        kind: SourceKind::Fuel,
    };
    let links = (1..=BRANCHES)
        .map(|b| Link {
            a: 0,
            b,
            capacity: 81_000,
            kind: LinkKind::Cable { rated_tier: 7 },
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: BRANCHES + 1,
        links,
        sources: vec![source],
        stores: vec![],
    });
    grid.add_fuel(0, FUEL);
    grid
}

// The host owns the physical grid between visits. The terminal list is
// compiled in actual chunk order. Compare rebinding it with reusing it.
pub(crate) struct Owner {
    spare: Plant,
    terminals: std::sync::Arc<[(usize, usize)]>,
    cached: bool,
    recheck: bool,
}

impl Owner {
    pub(crate) fn new(site: &Site, recheck: bool, cached: bool) -> Self {
        Self {
            spare: Plant::new(grid(0), Box::new(FlowAllocator)),
            terminals: site
                .by_chunk
                .iter()
                .map(|&id| {
                    let id = id as usize;
                    (id, 1 + branch(position(id).chunk()))
                })
                .collect(),
            cached,
            recheck,
        }
    }

    pub(crate) fn bind(&self, plant: &mut Plant) {
        if self.cached {
            plant.bind_machine_nodes(&self.terminals);
            return;
        }
        for &(id, node) in self.terminals.iter() {
            plant.set_machine_node(id, node);
        }
    }

    pub(crate) fn swap(&mut self, plant: &mut Plant) {
        if self.recheck {
            std::mem::swap(plant.grid_mut(), self.spare.grid_mut());
        } else {
            plant.exchange_grid(&mut self.spare);
        }
    }
}

pub(crate) struct Site {
    pub(crate) plant: Plant,
    // 仅列出实际有设备的格子。按区块坐标、块内局部下标预编译全量读取顺序。
    pub(crate) by_chunk: Vec<u32>,
}

impl Site {
    pub(crate) fn build(powered: usize) -> Self {
        let mut plant = Plant::new(grid(powered), Box::new(FlowAllocator));
        let recipe = Recipe {
            id: 1,
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: 1_000,
                power: POWER,
            }],
        };
        let mut slots = Vec::with_capacity(COUNT);
        for id in 0..COUNT {
            let pos = position(id);
            let port = Port {
                node: 1 + branch(pos.chunk()),
                tier: 7,
                width: 1,
                seq: id as u32 + 1,
            };
            let mut m = Machine::new(7, 1, port, Inventory::new(200), Inventory::new(200));
            m.input.insert(1, initial_input(id));
            m.set_order(recipe.clone(), 60, 0).unwrap();
            let stable = plant.add_machine(m);
            slots.push((pos.chunk(), pos.local().index(), stable as u32));
        }
        slots.sort_unstable();
        let by_chunk = slots.into_iter().map(|(_, _, id)| id).collect();
        Self { plant, by_chunk }
    }

    // 逐事件与跳算两侧都按独立的安装顺序公式核对各支线负载和每台生产状态。
    pub(crate) fn verify(&self, powered: usize, reference: Option<&Site>) -> (u64, u64) {
        let plant = &self.plant;
        assert_eq!(plant.now_ms(), TARGET);
        assert_eq!(plant.next_machine_id(), COUNT);
        assert_eq!(self.by_chunk.len(), COUNT);
        assert_eq!(plant.grid().fuel(0), FUEL - powered as u64 * POWER * TARGET);
        assert_eq!(plant.flows().source_out, [powered as u64 * POWER]);
        if let Some(other) = reference {
            assert_eq!(plant.flows(), other.plant.flows());
            assert_eq!(self.by_chunk, other.by_chunk);
        } else {
            // 独立从安装编号还原坐标，要求覆盖全部机器且块内外均严格递增。
            let keys = self.by_chunk.iter().map(|&id| {
                assert!((id as usize) < COUNT);
                let pos = position(id as usize);
                (pos.chunk(), pos.local().index())
            });
            assert!(keys.is_sorted_by(|a, b| a < b));
        }
        let rows = plant.production_snapshot(1, 2);
        assert_eq!(rows.len(), COUNT);
        let mut links = [0; BRANCHES];
        let mut by_id = 0;
        for (id, row) in rows.iter().enumerate() {
            let on = u64::from(id < powered);
            let expected = expected_row(id, powered);
            let link = id / 20_000 * 20 + (id / 500 % 4) * 5 + (id / 10 % 5);
            links[link] += on * POWER;
            assert_eq!(row.id, id);
            assert_eq!(row.next_seq, on * 26);
            assert_eq!(
                (
                    row.energy_used,
                    row.input,
                    row.output,
                    row.remaining_batches
                ),
                expected
            );
            let (energy, input, output, remaining) = expected;
            by_id = mix(by_id, energy, input, output, remaining);
            if let Some(other) = reference {
                assert!(
                    *plant.machine(id) == *other.plant.machine(id),
                    "machine {id}"
                );
            }
        }
        assert_eq!(plant.flows().link_used, links);
        let spatial = self.by_chunk.iter().fold(0, |sum, &id| {
            let (energy, input, output, remaining) = expected_row(id as usize, powered);
            mix(sum, energy, input, output, remaining)
        });
        assert_ne!(spatial, by_id);
        (spatial, by_id)
    }
}

// 到 25,500 ms 时每台获电机器已完成 25 批，第 26 批仍在制。
fn expected_row(id: usize, powered: usize) -> (u64, u32, u32, u64) {
    if id < powered {
        (POWER * TARGET, initial_input(id) - 52, 25, 34)
    } else {
        (0, initial_input(id), 0, 60)
    }
}

#[test]
fn sparse_factory_spans_both_sides_of_zero_and_every_floor() {
    use std::collections::BTreeSet;
    assert_eq!(position(0), BlockPos::new(-320, -64, -256));
    assert_eq!(position(COUNT - 1), BlockPos::new(319, 255, 255));
    let mut slots = BTreeSet::new();
    let mut chunks = BTreeSet::new();
    let mut counts = [0; BRANCHES];
    for id in 0..COUNT {
        let pos = position(id);
        let chunk = pos.chunk();
        chunks.insert(chunk);
        assert!(slots.insert((chunk, pos.local().index())));
        counts[branch(chunk)] += 1;
    }
    assert_eq!(counts, [1_000; BRANCHES]);
    assert_eq!(chunks.len(), 40 * 32 * 20);
}
