//! 战斗存档共用：三乘三区块的暗室（泥土地面与顶棚），敌怪可以刷出。
use anyhow::Result;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

pub const TICK_MS: u32 = 1000;
pub const SEED: i64 = 11;
const DIRT: BlockId = BlockId(1);
const CEILING: u8 = 12;

pub fn registry() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    blocks
}

pub fn chunks() -> Vec<ChunkPos> {
    (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, 0, z)))
        .collect()
}

/// 3x3 个区块：y = 0 的泥土地面，y = 12 的泥土顶棚。顶棚下没有天光，敌怪可以刷出。
fn chunk() -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), DIRT);
            chunk.set(LocalPos::new(x, CEILING, z), DIRT);
        }
    }
    chunk
}

/// 建档。
pub fn make_save(dir: &Path) -> Result<Registry> {
    let blocks = registry();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    for pos in chunks() {
        store.put(pos, &chunk());
    }
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}
