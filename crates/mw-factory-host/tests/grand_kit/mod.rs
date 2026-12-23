//! 大堆芯与整机机组的测试场地：照蓝图搭、装料、推进。
#![allow(dead_code)]

use mw_factory_host::{structure_blueprints, FactoryState};
use mw_machine::Machine;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{preview, Blueprint, Facing};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub const POOL_ID: &str = "base:pool_core";
pub const GRAND_TURBINE_ID: &str = "base:grand_turbine";
/// 大堆芯的控制器，朝北。池中心在它后面九格。
pub const POOL: BlockPos = BlockPos::new(0, 20, 0);
/// 机组的控制器，在大堆芯左边，进汽端正对蒸汽口，隔两格管道。
pub const GRAND: BlockPos = BlockPos::new(-65, 20, 8);
pub const STEAM: [[i32; 3]; 4] = [[-9, 0, 6], [-9, 0, 8], [-9, 0, 10], [-9, 0, 12]];
pub const WATER: [[i32; 3]; 4] = [[9, 0, 6], [9, 0, 8], [9, 0, 10], [9, 0, 12]];
pub const FRESH: [i32; 3] = [-2, 0, 18];
/// 进汽口、冷凝水出口与能量口，也都相对大堆芯的控制器。
pub const INLETS: [[i32; 3]; 4] = [[-12, 0, 6], [-12, 0, 10], [-12, -2, 8], [-12, 2, 8]];
pub const OUTLETS: [i32; 6] = [-47, -43, -37, -33, -27, -23];
/// 三级低压缸的冷水入口，与对面的温水出口。
pub const COLD: [[i32; 3]; 3] = [[-45, 0, 12], [-35, 0, 12], [-25, 0, 12]];
pub const WARM: [[i32; 3]; 3] = [[-45, 0, 4], [-35, 0, 4], [-25, 0, 4]];

pub struct Site {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
}

pub fn at(d: [i32; 3]) -> BlockPos {
    POOL.offset(d)
}

impl Site {
    pub fn open() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        // 厂房图里由别的包登记的方块，这里只当普通实心块。
        for name in [
            "concrete",
            "fence_steel",
            "vault_panel_lit_bright",
            "door_shutter",
        ] {
            let name = format!("base:{name}");
            if reg.lookup(&name).is_none() {
                reg.register(mw_world::BlockDef::solid(&name, 0)).unwrap();
            }
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for cx in -5..=1 {
            for cy in 0..=1 {
                for cz in -1..=1 {
                    world.insert_chunk(ChunkPos::new(cx, cy, cz), Chunk::filled(AIR));
                }
            }
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    pub fn flush(&mut self) {
        let events = self.world.drain_events();
        assert!(self
            .state
            .on_events(&self.world, &events, &mut self.chests)
            .is_empty());
    }

    pub fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    /// 照蓝图搭一座：口位全放外壳，再由调用方换上要的口。
    pub fn build(&mut self, id: &str, controller: &str, pos: BlockPos, facing: Facing) {
        let bp = structure_blueprints(&self.reg)
            .iter()
            .map(|json| Blueprint::from_json(json, &self.reg).unwrap())
            .find(|bp| bp.id == id)
            .unwrap();
        let shell = self.reg.lookup("base:shell_t1").unwrap();
        for c in preview(&bp, pos, facing, 0) {
            // 部件格放部件，别的壳格放外壳。
            let part = mw_mod_powerplant::PLANT_PARTS
                .iter()
                .any(|p| self.reg.lookup(p.block()) == Some(c.allowed[0]));
            let block = match c.allowed.contains(&shell) && !part {
                true => shell,
                false => c.allowed[0],
            };
            self.world.set_block(c.pos, block);
        }
        self.put(pos, controller);
    }

    pub fn pool(&mut self, steam: &[[i32; 3]]) {
        self.build(POOL_ID, "pool_core_controller_t6", POOL, Facing::North);
        for &d in steam {
            self.put(at(d), "fission_steam_port_t3");
        }
        for d in WATER {
            self.put(at(d), "port_fluid_in_t7");
        }
        self.put(at(FRESH), "port_item_in");
        self.put(at([2, 0, 18]), "port_item_out");
        self.flush();
    }

    pub fn grand(&mut self, inlets: &[[i32; 3]], outlets: &[i32]) {
        let id = GRAND_TURBINE_ID;
        self.build(id, "grand_turbine_controller_t6", GRAND, Facing::West);
        for &d in inlets {
            self.put(at(d), "turbine_steam_inlet_t3");
        }
        for &x in outlets {
            self.put(at([x, -4, 8]), "turbine_condensate_outlet_t3");
        }
        self.put(at([-59, 0, 5]), "port_energy_t6");
        self.put(at([-59, 0, 11]), "port_energy_t6");
        self.flush();
    }

    /// 让口机器接上、开好容量，不走时间。
    pub fn wake(&mut self, plants: usize) {
        assert_eq!(self.state.powerplants.count(), plants);
        self.state.advance(0).unwrap();
    }

    pub fn machine<R>(&mut self, d: [i32; 3], f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(at(d), f).unwrap()
    }

    pub fn fill(&mut self, d: [i32; 3], fluid: &str, ml: u32) {
        let id = self.state.industry.shop.fluid_id(fluid).unwrap();
        let put = self.machine(d, |m| m.tanks_in[0].write().unwrap().fill(id, ml));
        assert_eq!(put, Ok(ml));
    }

    pub fn rods(&mut self, n: u32) {
        let id = self.item("fission_rod_fresh");
        assert_eq!(self.machine(FRESH, |m| m.input.insert(id, n)), n);
    }

    pub fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    pub fn tanks(&mut self, cells: &[[i32; 3]]) -> u32 {
        let read = |m: &mut Machine| -> u32 {
            m.tanks_in
                .iter()
                .chain(&m.tanks_out)
                .filter_map(|t| t.read().unwrap().contents())
                .map(|(_, n)| n)
                .sum()
        };
        cells.iter().map(|&d| self.machine(d, read)).sum()
    }

    pub fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
        }
    }

    pub fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }
}
