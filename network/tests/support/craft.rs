//! 合成与背包类命令测试共用：带火把变体的小世界，和直接写进存档的玩家分片（含合成格）。
use anyhow::{anyhow, Result};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player_store::{Mode, PlayerState};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

pub const P: u64 = 7;

/// 石柱的位置，在石板地上。
pub const PILLAR: [i32; 3] = [4, 1, 3];

/// 玩家 7 站的位置，在石板地（y=0）上。
pub const SPOT: [f64; 3] = [2.5, 1.0, 2.5];

/// 建分代存档：参考方块表（含火把五个变体），y=0 一层石头地。
pub fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(|e| anyhow!(e))?;
    mw_sandbox::blocks::register_basic_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:berry,base:plank".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let stone = mw_world::BlockRegistry::lookup(&blocks, "base:stone").expect("stone");
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    // 一根石柱：火把可以贴在它的侧面上。
    chunk.set(
        LocalPos::new(PILLAR[0] as u8, PILLAR[1] as u8, PILLAR[2] as u8),
        stone,
    );
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

/// 预置玩家 7 的分片：新玩家默认，`tweak` 再按基础沙盒物品表改它（合成格、背包、模式）。
pub fn seed_player(
    dir: &Path,
    blocks: &Registry,
    tweak: impl FnOnce(&ItemRegistry, &mut PlayerState),
) -> Result<()> {
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut state = PlayerState {
        player: PlayerId(P),
        revision: 1,
        position: SPOT,
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: Mode::Survival,
        survival: PlayerInv::new(),
        creative: PlayerInv::new(),
        health: 20,
        air_ms: 10_000,
        diet: Vec::new(),
        dimension: mw_player_store::MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
    };
    tweak(&items, &mut state);
    let mut world = DirStore::open(dir, blocks)?;
    let base = world.generation().ok_or_else(|| anyhow!("no generation"))?;
    world.begin_batch();
    mw_network::authority::stage_saved_player(&mut world, &items, base, &[state])?;
    world.flush()?;
    Ok(())
}

/// 一件物品。
pub fn stack(items: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(items.id(key).expect("item"), count)
}

/// 落盘后读回玩家 7 的完整快照。
pub fn player_on_disk(dir: &Path, blocks: &Registry) -> Result<PlayerState> {
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let mut store = DirStore::open_readonly(dir, blocks)?;
    mw_network::authority::load_saved_player(&mut store, &items, PlayerId(P))?
        .ok_or_else(|| anyhow!("player missing"))
}
