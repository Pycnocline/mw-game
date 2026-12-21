//! 战斗存档共用：三乘三区块的夜里的露天平地（泥土地面），敌怪可以刷出。
use anyhow::Result;
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta, ENVIRONMENT_DOMAIN};
use mw_world::environment::{Environment, TimeOfDay, DEFAULT_DAY_MS};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

pub const TICK_MS: u32 = 1000;
pub const SEED: i64 = 11;
const DIRT: BlockId = BlockId(1);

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

/// 3x3 个区块：y = 0 的泥土地面，露天。世界从午夜起算，夜里露天地表也暗，敌怪可以刷出。
fn chunk() -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), DIRT);
        }
    }
    chunk
}

/// 写入夜里的环境：新档默认从白天开始，白天露天地表是亮的，敌怪刷不出。
fn write_night(store: &mut DirStore) -> Result<()> {
    let mut env = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
    env.set_time_of_day(TimeOfDay::Midnight.phase_ms(DEFAULT_DAY_MS));
    store.write_state(ENVIRONMENT_DOMAIN, &env.to_bytes())?;
    Ok(())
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
    write_night(&mut store)?;
    // 新手保护期内敌怪不索敌；这里考察追击与受伤，所以玩家 7 先出过手，保护已结束。
    struct Nobody;
    impl mw_mod_combat::host::ActorLookup for Nobody {
        fn actor(&self, _: u64) -> Option<mw_mod_combat::host::ActorInfo> {
            None
        }
    }
    let mut host = mw_mod_combat::host::CombatHost::open(SEED as u64, 0, None, &Nobody)
        .unwrap()
        .0;
    host.player_struck(0, 7);
    store.write_state(mw_mod_combat::host::COMBAT_STATE_DOMAIN, &host.save())?;
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}
