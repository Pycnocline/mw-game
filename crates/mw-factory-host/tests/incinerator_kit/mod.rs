//! 焚烧炉场景：建世界、搭炉子、喂料与记账，供几个测试文件共用。
#![allow(dead_code)] // 每个测试文件只用到其中一部分

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

/// 烟囱最高一格（y=16）伸进上面的区块。
pub const O: BlockPos = BlockPos::new(2, 12, 8);
pub const ABOVE: ChunkPos = ChunkPos::new(0, 1, 0);

pub fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

pub const ITEM_IN: [i32; 3] = [-1, 0, 1];
pub const ASH_OUT: [i32; 3] = [0, -1, 1];
pub const POWER_A: [i32; 3] = [1, 0, 1];
pub const POWER_B: [i32; 3] = [0, 0, 2];

pub struct Site {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
    pub now: u64,
}

impl Site {
    pub fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, now) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.insert_chunk(ABOVE, Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            now,
        }
    }

    pub fn flush(&mut self) {
        assert!(self.flush_dropping().is_empty());
    }

    /// 单机的事件入口：同一批事件走 `on_events_with_chests`。
    pub fn flush_single_player(&mut self) {
        let events = self.world.drain_events();
        let back =
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests);
        assert!(back.is_empty());
    }

    pub fn flush_dropping(&mut self) -> Vec<mw_machine::Dropped> {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests)
    }

    pub fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 3×3×3 炉体的表面（y 为 2 至 4 只有后侧中间一列，是烟囱）：控制器在前面中心，口方块放在蓝图的口位置，其余是内衬，中心空着。
    pub fn build(&mut self) {
        for x in -1..=1 {
            for y in -1..=4 {
                for z in 0..=2 {
                    if (x, y, z) != (0, 0, 1) && (y <= 1 || (x, z) == (0, 2)) {
                        self.put([x, y, z], "incinerator_large_liner_t3");
                    }
                }
            }
        }
        self.put([0, 0, 0], "incinerator_large_controller_t3");
        self.put(ITEM_IN, "port_item_in");
        self.put(ASH_OUT, "port_item_out");
        self.put(POWER_A, "port_energy_t3");
        self.put(POWER_B, "port_energy_t3");
        self.flush();
    }

    pub fn insert(&mut self, d: [i32; 3], key: &str, n: u32) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
        self.state.industry.with_machine(at(d), put).unwrap()
    }

    pub fn count(&self, d: [i32; 3], out: bool, key: &str) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let read = |m: &mw_machine::Machine| {
            if out {
                m.output.count(id)
            } else {
                m.input.count(id)
            }
        };
        self.state.industry.read_machine(at(d), read).unwrap()
    }

    pub fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
            self.now += step_ms;
        }
    }

    /// 电网里全部发电缓冲的合计（毫单位）。
    pub fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }

    /// 账目：发电缓冲、入口口里剩的塑料边角与秸秆、出料口的灰。
    pub fn ledger(&self) -> [u64; 4] {
        [
            self.buffered(),
            u64::from(self.count(ITEM_IN, false, "plastic_scrap")),
            u64::from(self.count(ITEM_IN, false, "straw")),
            u64::from(self.count(ASH_OUT, true, "ash")),
        ]
    }
}
