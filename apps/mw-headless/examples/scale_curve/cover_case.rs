//! 信号件与报警灯：每个箱子贴一个信号件、旁边放一盏报警灯，每 250 毫秒全部翻转一次。
//! 走工厂宿主的事件、推进与外观接口，不含光照和网格。
use super::tick::TICK_MS;
use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::hash::{DefaultHasher, Hash, Hasher};

/// 每几刻翻转一次箱子里的存量。
const FLIP_EVERY: u64 = 5;

/// 一片贴着信号件的箱子和它们的报警灯。
pub struct Alarmed {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    at: Vec<BlockPos>,
    ore: u32,
    tick: u64,
}

impl Alarmed {
    /// `n` 组箱子、信号件、报警灯。
    pub fn build(n: usize) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let ore = items.id("copper_ore").unwrap().0;
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let side = (n as f64).sqrt().ceil() as i32;
        let mut world = World::new();
        for x in 0..=side * 3 / 16 {
            for z in 0..=side * 3 / 16 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        let at: Vec<BlockPos> = (0..n as i32)
            .map(|i| BlockPos::new(i % side * 3, 4, i / side * 3))
            .collect();
        let chest = reg.lookup("base:chest").unwrap();
        let lamp = reg.lookup("base:alarm_lamp").unwrap();
        for &p in &at {
            world.set_block(p, chest);
            world.set_block(p.offset([1, 0, 0]), lamp);
        }
        let mut chests = Containers::new(&reg, 64);
        let events = world.drain_events();
        state.on_events(&world, &events, &mut chests);
        for &p in &at {
            state.industry.configure(p, "cover:2:signal:stock").unwrap();
        }
        state.on_events(&world, &[], &mut chests);
        Self {
            reg,
            world,
            state,
            chests,
            at,
            ore,
            tick: 0,
        }
    }

    /// 推进一刻；每第五刻先把所有箱子在空与半满之间换一次。
    pub fn step(&mut self) {
        if self.tick % FLIP_EVERY == 0 {
            let fill = self.tick / FLIP_EVERY % 2 == 0;
            for &p in &self.at {
                let chest = self.chests.chest_at(&self.world, p).unwrap();
                let mut chest = chest.write().unwrap();
                if fill {
                    chest.give(Stack {
                        item: self.ore,
                        count: 896,
                    });
                } else {
                    while chest.take(896, &|_| true).is_some() {}
                }
            }
        }
        self.tick += 1;
        self.state.advance(TICK_MS).unwrap();
        for (pos, id) in self.state.take_block_edits(&self.world) {
            self.world.set_block_with(pos, id, &self.reg);
        }
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 全部信号强度与灯的外观摘要。
    pub fn digest(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        for &p in &self.at {
            self.state.industry.signal_at(p).hash(&mut hash);
            self.world
                .block(p.offset([1, 0, 0]))
                .map(|b| b.0)
                .hash(&mut hash);
        }
        hash.finish()
    }
}
