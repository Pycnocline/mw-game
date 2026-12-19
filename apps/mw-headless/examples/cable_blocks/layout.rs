//! 一圈方块连成正方形，每区沿环依次安装一台燃料机和一千台加工机。
use mw_machine::{
    CableKind, Factory, FuelSpec, GeneratorKind, MachineKind, Mode, Plant, Recipe, TIER_CAPACITY,
};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockId, BlockPos, Chunk, Face, World, AIR};

pub(super) const SECTOR: usize = 1_280;
pub(super) const LOADS: usize = 1_000;
pub(super) const POWER: u64 = 20;
pub(super) const OUTPUT: u64 = POWER * LOADS as u64;
pub(super) const FUEL: u64 = 10_000_000_000;
pub(super) const CAPACITY: u64 = TIER_CAPACITY[7];
pub(super) const BATCH_MS: u64 = 1_000;
pub(super) const ORDERS: u64 = 256;

const CABLE: BlockId = BlockId(1);
const MACHINE: BlockId = BlockId(2);
const GENERATOR: BlockId = BlockId(3);

pub(crate) struct Site {
    pub(crate) world: World,
    pub(crate) factory: Factory,
    pub(super) positions: Vec<BlockPos>,
    pub(super) by_node: Vec<usize>,
    pub(super) nodes: Vec<usize>,
    pub(super) live: usize,
    pub(super) closed: Vec<i64>,
}

pub(super) fn stock(id: usize) -> u32 {
    2 * ORDERS as u32 + (id % 79) as u32
}

fn register() -> Factory {
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    f.cables.register(
        CABLE,
        CableKind {
            rated_tier: 7,
            capacity: CAPACITY,
        },
    );
    f.machines.register(
        MACHINE,
        MachineKind {
            tier: 7,
            slots: 1,
            width: 1,
            input_cap: 600,
            output_cap: 600,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    f.power.register_generator(
        GENERATOR,
        GeneratorKind {
            tier: 7,
            width: 1,
            max_output: OUTPUT,
            priority: 0,
            fuel: Some(FuelSpec {
                tank: FUEL,
                values: vec![(3, FUEL)],
            }),
            free: None,
        },
    );
    f
}

fn square(len: usize) -> Vec<BlockPos> {
    let side = (len / 4) as i32;
    let h = side / 2;
    (0..4)
        .flat_map(|dir| {
            (0..side).map(move |offset| {
                let (x, z) = match dir {
                    0 => (offset, 0),
                    1 => (side, offset),
                    2 => (side - offset, side),
                    _ => (0, side - offset),
                };
                BlockPos::new(x - h, 8, z - h)
            })
        })
        .collect()
}

impl Site {
    pub(crate) fn new(sectors: usize, limited: bool) -> Self {
        assert!((4..=200).contains(&sectors) && sectors % 4 == 0);
        let live = if limited { sectors * 3 / 4 } else { sectors };
        let len = sectors * SECTOR;
        let positions = square(len);
        let mut world = World::new();
        for pos in &positions {
            if !world.is_loaded(pos.chunk()) {
                world.insert_chunk(pos.chunk(), Chunk::default());
            }
        }
        // 先装载空区块。后续只交给工厂真实的放置事件，保留安装顺序。
        world.drain_events();
        for &p in &positions {
            assert_eq!(world.set_block(p, CABLE), Some(AIR));
        }
        let mut closed = vec![0_i64; len];
        for sector in 0..sectors {
            let center = sector * SECTOR + SECTOR / 2;
            let p = positions[center].neighbor(Face::NegY);
            assert_eq!(world.set_block(p, GENERATOR), Some(AIR));
            if sector < live {
                closed[center] = -(OUTPUT as i64);
            }
            // 两侧各装 500 台。每 16 格留一格供拆接，不会拆掉终端的接点。
            for k in 0..LOADS / 2 {
                let distance = 1 + k + k / 15;
                for index in [center - distance, center + distance] {
                    let p = positions[index].neighbor(Face::PosY);
                    assert_eq!(world.set_block(p, MACHINE), Some(AIR));
                    if sector < live {
                        closed[index] = POWER as i64;
                    }
                }
            }
        }
        // 各区源负载平衡，闭环最短路都在区内。顺环前缀和即边上的有向流量。
        let mut balance = 0;
        for f in &mut closed {
            balance += *f;
            *f = balance;
        }
        assert_eq!(balance, 0);
        let mut factory = register();
        let events = world.drain_events();
        assert!(factory.on_events(&world, &events).is_empty());
        world.take_dirty();
        assert_eq!(factory.plant.next_machine_id(), sectors * LOADS);
        for sector in 0..live {
            let p = positions[sector * SECTOR + SECTOR / 2].neighbor(Face::NegY);
            assert_eq!(
                factory.power.insert_fuel(factory.plant.grid_mut(), p, 3, 1),
                1
            );
        }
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
        for id in 0..sectors * LOADS {
            let mut m = factory.plant.machine_mut(id);
            m.input.insert(1, stock(id));
            m.set_order(recipe.clone(), ORDERS, 0).unwrap();
        }
        let mut by_node: Vec<_> = (0..len).collect();
        by_node.sort_unstable_by_key(|&i| positions[i]);
        let mut nodes = vec![0; len];
        for (node, &i) in by_node.iter().enumerate() {
            nodes[i] = node;
            assert_eq!(factory.cable_node(positions[i]), Some(node));
        }
        Self {
            world,
            factory,
            positions,
            by_node,
            nodes,
            live,
            closed,
        }
    }

    pub(crate) fn cut(&self, turn: usize) -> usize {
        let fraction = (turn as u32).wrapping_mul(0x9e37_79b9);
        let sector = ((u64::from(fraction) * self.live as u64) >> 32) as usize;
        let center = sector * SECTOR + SECTOR / 2;
        let distance = 16 * (1 + (turn * 11 % 30));
        let index = if turn % 2 == 0 {
            center - distance
        } else {
            center + distance
        };
        let p = self.positions[index];
        assert_ne!(self.closed[index], 0);
        for face in Face::ALL {
            assert!(!matches!(
                self.world.block_or_air(p.neighbor(face)),
                MACHINE | GENERATOR
            ));
        }
        index
    }

    pub(crate) fn edit(&mut self, index: usize, remove: bool, rebuild: bool) {
        let p = self.positions[index];
        let (old, new) = if remove { (CABLE, AIR) } else { (AIR, CABLE) };
        assert_eq!(self.world.set_block(p, new), Some(old));
        let events = self.world.drain_events();
        if rebuild {
            self.factory.rebuild_cables();
        }
        assert!(self.factory.on_events(&self.world, &events).is_empty());
        let dirty = self.world.take_dirty();
        assert_eq!(dirty.len(), 2);
        assert!(dirty.contains(&self.positions[index - 1].chunk()));
        assert!(dirty.contains(&self.positions[index + 1].chunk()));
        assert_ne!(
            self.positions[index - 1].chunk(),
            self.positions[index + 1].chunk()
        );
    }
}
