//! 电网与机器：分支星形（Plant 直驱）与实体长干线（世界命令布置，走生产接线）。
use super::tick::{SEED, TICK_MS};
use mw_machine::{Inventory, Machine, Mode, Plant, Recipe};
use mw_mod_machine::{AllocStrategy, MachineModule, RecipeSpec, MACHINE_ID};
use mw_mod_power::{BlockPowerModule, BLOCK_POWER_ID};
use mw_power::{FlowAllocator, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};

const POWER: u64 = 20;
const FUEL: u64 = 150_000_000_000;
const PER_BRANCH: usize = 1_000;

/// 一座分支星形工厂：每千台机器一条支线，整秒批次。
pub struct Star(Plant);

impl Star {
    /// 建 `n` 台机器，电源按全部供电给足。
    pub fn build(n: usize) -> Self {
        let branches = n.div_ceil(PER_BRANCH);
        let source = Source {
            port: Port {
                node: 0,
                tier: 7,
                width: 100,
                seq: 0,
            },
            priority: 0,
            max_output: n as u64 * POWER,
            kind: SourceKind::Fuel,
        };
        let links = (1..=branches)
            .map(|b| Link {
                a: 0,
                b,
                capacity: 81_000,
                kind: LinkKind::Cable { rated_tier: 7 },
            })
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes: branches + 1,
            links,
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
                duration_ms: 1_000,
                power: POWER,
            }],
        };
        for id in 0..n {
            let port = Port {
                node: 1 + id / PER_BRANCH,
                tier: 7,
                width: 1,
                seq: id as u32 + 1,
            };
            let mut m = Machine::new(7, 1, port, Inventory::new(200), Inventory::new(200));
            m.input.insert(1, 120 + (id % 79) as u32);
            m.set_order(recipe.clone(), 60, 0).unwrap();
            plant.add_machine(m);
        }
        Self(plant)
    }

    /// 推进一刻。
    pub fn step(&mut self) {
        self.0.advance_to(self.0.now_ms() + TICK_MS).unwrap();
    }

    /// 剩余燃料与全部产物数量混成的摘要。
    pub fn digest(&self) -> u64 {
        (0..self.0.next_machine_id()).fold(self.0.grid().fuel(0), |hash, id| {
            let made = self.0.machine(id).output.count(2);
            hash.rotate_left(5).wrapping_mul(31) ^ u64::from(made)
        })
    }
}

/// 实体长干线：一条连续电缆，两侧分别紧贴等距发电机和一格一台的机器。
pub struct Trunk {
    pub(super) world: World,
}

impl Trunk {
    fn submit(world: &mut World, op: &mut u64, target: &str, command: String) {
        *op += 1;
        let revision = world.revision(target).unwrap();
        let cmd = RawCmd {
            target: target.into(),
            player: 1,
            op: *op,
            expected_revision: revision,
            payload: command.into_bytes(),
        };
        world
            .submit(cmd)
            .unwrap_or_else(|e| panic!("干线命令失败 {e:?}"));
    }

    /// 建 `n` 台机器，每 20 台配一台发电机。
    pub fn build(n: usize) -> Self {
        let recipe = RecipeSpec {
            id: 1,
            name: "base:stamp_copper_plate".into(),
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            duration_ms: 1_000,
            power: POWER,
        };
        let mut modules = ModuleSet::new();
        modules
            .add(BlockPowerModule)
            .add(MachineModule::new(AllocStrategy::Flow, vec![recipe]).wired());
        mw_headless::wire_circuit(&mut modules);
        let cfg = WorldConfig {
            tick_ms: TICK_MS as _,
            threads: 1,
            seed: SEED,
        };
        let mut world = modules.build(cfg).unwrap();
        let mut op = 0;
        let mut put = |target: &str, text: String| Self::submit(&mut world, &mut op, target, text);
        let generators = (n / 20).max(1);
        for x in 0..n {
            put(BLOCK_POWER_ID, format!("place {x} 0 1 base:cable"));
        }
        for i in 0..generators {
            let x = i * n / generators;
            put(BLOCK_POWER_ID, format!("place {x} 0 0 base:generator"));
            put(BLOCK_POWER_ID, format!("fuel {x} 0 0 base:coal 64"));
        }
        for x in 0..n {
            put(MACHINE_ID, format!("place_machine {x} 0 2 1 1 64"));
            put(MACHINE_ID, format!("insert {x} 0 2 1 64"));
            put(MACHINE_ID, format!("order {x} 0 2 1 32"));
        }
        Self { world }
    }

    /// 推进一刻。
    pub fn step(&mut self) {
        self.world.advance(TICK_MS).unwrap();
    }

    /// 世界摘要。
    pub fn digest(&self) -> u64 {
        self.world.digest()
    }
}
