//! 七种跨区块设备摆在一处，外加随机装卸、编辑与重启，供“区块不在场不丢东西”的对照测试使用。
#![allow(dead_code)] // 每个测试文件只用到其中一部分

mod layout;

pub use layout::*;
use mw_factory_host::FactoryState;
use mw_machine::Dropped;
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore, SaveError, StateStore};
use mw_world::{
    BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Default, PartialEq, Eq, Debug, Clone)]
pub struct Mem(pub BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

pub fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let extra = mw_content::shard_items::ENDGAME_GROUPS;
    mw_content::shard_extra::register_extra_blocks(&mut reg, extra).unwrap();
    reg
}

pub struct Site {
    pub reg: Registry,
    pub world: World,
    /// 流出的区块。
    pub away: BTreeMap<ChunkPos, Chunk>,
    pub state: FactoryState,
    pub chests: Containers,
    pub single_player: bool,
}

impl Site {
    pub fn open(single_player: bool, store: Option<&mut DirStore>) -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world: World::new(),
            away: BTreeMap::new(),
            state,
            chests,
            single_player,
        }
    }

    pub fn id(&self, name: &str) -> BlockId {
        self.reg.lookup(&format!("base:{name}")).unwrap()
    }

    pub fn build(&mut self) {
        for c in chunks() {
            self.world.insert_chunk(c, Chunk::filled(AIR));
        }
        for (pos, name) in layout() {
            self.world.set_block(pos, self.id(name));
        }
        assert!(self.flush().is_empty());
        for c in ALL {
            assert!(self.state.structures.formed(c), "{c:?} 没成形");
        }
        self.supply();
        self.order(3);
        for (at, mu) in [
            (ARRAY.offset([0, 0, 1]), 3_500_000_000),
            (TOWER.offset([0, -1, 0]), 200_000_000_000_000),
        ] {
            let f = &mut self.state.industry.shop.factory;
            let i = f.power.site_store(at).unwrap();
            f.plant.grid_mut().set_stored(i, mu);
        }
    }

    /// 给各台设备补料：放不下的不放，两边做同样的事结果就相同。
    pub fn supply(&mut self) {
        for (pos, key, n) in [
            (SMELTER.offset([0, 0, -1]), "iron_ore", 9),
            (BURNER.offset([-1, 0, 1]), "plastic_scrap", 7),
            (TURBINE, "turbine_rotor_iron", 1),
        ] {
            let id = self.state.industry.items().id(key).unwrap().0;
            self.state
                .industry
                .with_machine(pos, |m| m.input.insert(id, n));
        }
        for (pos, key, ml) in [
            (SMELTER.offset([0, 1, 0]), "coolant", 200),
            (TURBINE.offset([0, 0, 5]), "steam", 3_000),
        ] {
            let fluid = self.state.industry.shop.fluid_id(key).unwrap();
            self.state.industry.with_machine(pos, |m| {
                let mut tank = m.tanks_in[0].write().unwrap();
                let room = tank.space().min(ml);
                let _ = tank.fill(fluid, room);
            });
        }
        for at in [SMELTER.offset([0, 0, 3]), KILN.offset([-3, 0, 0])] {
            self.state.industry.add_fuel(at, "coal", 8);
        }
    }

    pub fn order(&mut self, batches: u32) {
        let now = self.state.industry.now_ms();
        for (p, deg) in [(SMELTER, 1000), (KILN, 500)] {
            let (x, y, z) = (p.x, p.y, p.z);
            for line in [
                format!("furnace_bricks {x} {y} {z} 1"),
                format!("furnace_order {x} {y} {z} {batches} {deg}"),
            ] {
                let _ = self.state.thermal.command(now, line.as_bytes());
            }
        }
    }

    /// 把积下的世界事件交给宿主，返回退出来的货物。单机宿主先滤掉纯地形区块的流入。
    pub fn flush(&mut self) -> Vec<Dropped> {
        let events = self.world.drain_events();
        if !self.single_player {
            return self.state.on_events(&self.world, &events, &mut self.chests);
        }
        let device: Vec<WorldEvent> = events
            .iter()
            .copied()
            .filter(|e| match e {
                WorldEvent::ChunkLoaded(c) => !self.world.chunk(*c).is_some_and(Chunk::is_empty),
                _ => true,
            })
            .collect();
        self.state
            .on_events_with_chests(&self.world, &device, &events, &mut self.chests)
    }

    pub fn unload(&mut self, c: ChunkPos) {
        if let Some(chunk) = self.world.remove_chunk(c) {
            self.away.insert(c, chunk);
        }
    }

    pub fn load(&mut self, c: ChunkPos) {
        if let Some(chunk) = self.away.remove(&c) {
            self.world.insert_chunk(c, chunk);
        }
    }

    /// 全部状态域的字节：存量、缓冲、订单、进度、口机器库存，一处不同就不相等。
    pub fn saved(&mut self) -> Mem {
        let mut mem = Mem::default();
        assert!(self.state.save_domains(&mut mem).is_empty());
        // 场景里没有调度管网，这个域只剩“下次何时看一眼”的拍子，随管网重建而变，与设备无关。
        mem.0.remove("pipes_routes");
        mem
    }

    pub fn stored(&self, at: BlockPos) -> Option<u64> {
        let f = &self.state.industry.shop.factory;
        Some(f.plant.grid().stored(f.power.site_store(at)?))
    }

    pub fn fuel(&self, at: BlockPos) -> Option<u64> {
        let f = &self.state.industry.shop.factory;
        Some(f.plant.grid().fuel(f.power.site_source(at)?))
    }

    /// 存档后重开：地形与状态同一代提交，读档那一刻没有任何区块在场。全部区块记为流出。
    pub fn restart(mut self) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mw-away-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = DirStore::create(&dir, &self.reg, Default::default()).unwrap();
        store.begin_batch();
        for c in chunks().collect::<Vec<_>>() {
            self.unload(c);
        }
        // 真实宿主只存改过的区块，这里当作全空的都没改过。
        for (&c, chunk) in self.away.iter().filter(|(_, k)| !k.is_empty()) {
            store.put(c, chunk);
        }
        assert!(self.state.save_domains(&mut store).is_empty());
        // 真实宿主总会写运行时域；工场位置索引以它为准判断是不是完整的一代。
        store.write_state("runtime_local", &[0]).unwrap();
        store.flush().unwrap();
        drop(store);
        let mut store = DirStore::open(&dir, &self.reg).unwrap();
        let now = self.state.industry.now_ms();
        let mut back = Self::open(self.single_player, Some(&mut store));
        back.state.align(now, &mut store).unwrap();
        back.away = self.away;
        let _ = std::fs::remove_dir_all(&dir);
        back
    }
}
