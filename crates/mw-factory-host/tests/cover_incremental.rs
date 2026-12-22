//! 面件与报警灯的增量处理对照全量重建：同一串随机操作喂给两个现场，一个每步先把缓存全部作废，
//! 逐步比较信号强度、开关状态、方块外观、库存和存档内容。

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_factory::{cover_item, CoverWant};
use mw_mod_logistics::site::Containers;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const BLOCKS: [&str; 8] = [
    "chest",
    "chest",
    "drawer_1",
    "tank",
    "alarm_lamp",
    "alarm_horn",
    "crusher",
    "drawer_hub",
];

#[derive(Default, PartialEq, Debug)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

/// 固定种子的线性同余数列。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 33) % n
    }
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 每步先把缓存作废，当作对照。
    full: bool,
}

fn cells() -> impl Iterator<Item = BlockPos> {
    (0..5).flat_map(|x| (0..3).flat_map(move |z| (4..6).map(move |y| BlockPos::new(x + 13, y, z))))
}

impl Site {
    fn open(full: bool) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let chests = Containers::new(&reg, 64);
        let mut world = World::new();
        for x in 0..2 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        Self {
            reg,
            world,
            state,
            chests,
            full,
        }
    }

    fn feed(&mut self) {
        let events = self.world.drain_events();
        if self.full {
            self.state.invalidate_signal_caches();
        }
        self.chests.on_events(&self.world, &events);
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn pick(rng: &mut Rng) -> BlockPos {
        let all: Vec<BlockPos> = cells().collect();
        all[rng.below(all.len() as u64) as usize]
    }

    fn act(&mut self, rng: &mut Rng) {
        let at = Self::pick(rng);
        match rng.below(12) {
            0 | 1 => {
                let name = BLOCKS[rng.below(BLOCKS.len() as u64) as usize];
                let id = self.reg.lookup(&format!("base:{name}")).unwrap();
                self.world.set_block(at, id);
            }
            2..=5 => {
                let face = rng.below(6) as u8;
                let n = rng.below(15) as u8 + 1;
                let want = match rng.below(8) {
                    0 | 1 => Some(CoverWant::Signal("stock")),
                    2 => Some(CoverWant::Signal("working")),
                    3 => Some(CoverWant::Switch(n)),
                    4 => Some(CoverWant::Push {
                        pull: rng.below(2) == 0,
                        tier: 0,
                        keys: Vec::new(),
                    }),
                    5 => Some(CoverWant::Pump {
                        pull: rng.below(2) == 0,
                        tier: 0,
                    }),
                    _ => None,
                };
                let spec = cover_item(face, want.as_ref());
                if self.state.industry.configurable(at, &spec) {
                    self.state.industry.configure(at, &spec).unwrap();
                }
            }
            6..=8 => {
                if let Some(chest) = self.chests.chest_at(&self.world, at) {
                    let ore = self.state.industry.items().id("copper_ore").unwrap().0;
                    let mut chest = chest.write().unwrap();
                    if rng.below(2) == 0 {
                        chest.give(Stack {
                            item: ore,
                            count: (rng.below(900) + 100) as u32,
                        });
                    } else {
                        chest.take(rng.below(900) as u32 + 100, &|_| true);
                    }
                }
            }
            // 同一步里流出又流入，相当于区块重新载入。
            9 => {
                let c = at.chunk();
                if rng.below(4) == 0 {
                    let chunk = self.world.chunk(c).unwrap().clone();
                    self.world.insert_chunk(c, chunk);
                }
            }
            _ => {}
        }
        self.feed();
    }

    /// 推进一步并把该换的外观写回世界。
    fn tick(&mut self, ms: u64) {
        self.state.advance(ms).unwrap();
        if self.full {
            self.state.invalidate_signal_caches();
        }
        for (pos, id) in self.state.take_block_edits(&self.world) {
            self.world.set_block_with(pos, id, &self.reg);
        }
        self.feed();
    }

    fn seen(&mut self) -> (String, Mem) {
        let mut out = String::new();
        for pos in cells() {
            let block = self.world.block(pos).unwrap();
            let signal = self.state.industry.signal_at(pos);
            let chest = self.chests.chest_at(&self.world, pos);
            let level = chest.and_then(|c| c.read().unwrap().fill_level());
            out += &format!("{} {signal} {level:?};", block.0);
        }
        let mut mem = Mem::default();
        assert!(self.state.industry.save_state(&mut mem).is_empty());
        self.state.industry.save_transit(&mut mem).unwrap();
        assert!(mem.0.contains_key("pipes_covers"));
        (out, mem)
    }
}

#[test]
fn incremental_matches_full_rebuild() {
    let mut lit = 0;
    for seed in 0..12 {
        let (mut a, mut b) = (Site::open(false), Site::open(true));
        let (mut ra, mut rb) = (Rng(seed), Rng(seed));
        for step in 0..600 {
            a.act(&mut ra);
            b.act(&mut rb);
            let ms = 50 * (ra.below(6) + 1);
            rb.below(6);
            a.tick(ms);
            b.tick(ms);
            let (left, right) = (a.seen(), b.seen());
            assert_eq!(left.0, right.0, "种子 {seed} 第 {step} 步");
            assert!(left.1 == right.1, "种子 {seed} 第 {step} 步存档不同");
        }
        let twin = |n: &str| a.reg.lookup(n).unwrap();
        let on = [twin("base:alarm_lamp_lit"), twin("base:alarm_horn_lit")];
        lit += cells()
            .filter(|&p| on.contains(&a.world.block(p).unwrap()))
            .count();
    }
    assert!(lit > 0, "随机操作里应当有报警灯亮起");
}
