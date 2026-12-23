//! 箱子相关测试的共用存档：带箱子方块与预置容器的分代存档，以及读盘核对辅助。
use anyhow::Result;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::{Chest, Containers, CHEST_SLOTS};
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

pub const STONE: BlockId = BlockId(1);
pub const CHEST_BLOCK: BlockId = BlockId(3);
/// 触达内、视线畅通的箱子：箱内 8 个圆石在格 0，4 个沙在格 1。
pub const CHEST: [i32; 3] = [3, 1, 0];
/// 在触达内但被石墙挡住视线的箱子，内有 2 个圆石。
pub const WALLED: [i32; 3] = [2, 1, 4];
/// 超出触达的箱子，内有 2 个圆石。
pub const FAR: [i32; 3] = [12, 1, 0];
/// 在没有授权的区块里、距离很近的箱子，内有 2 个圆石。
pub const FOREIGN: [i32; 3] = [-1, 1, 0];

pub fn items() -> Arc<ItemRegistry> {
    Arc::new(mw_sandbox::builtin().unwrap().0)
}

fn stack(reg: &ItemRegistry, name: &str, n: u32) -> ItemStack {
    ItemStack::new(reg.id(name).unwrap(), n)
}

fn chest_with(reg: &Arc<ItemRegistry>, slots: &[(usize, &str, u32)]) -> Chest {
    let mut cells = vec![None; CHEST_SLOTS];
    for &(i, name, n) in slots {
        cells[i] = Some(stack(reg, name, n));
    }
    Chest::from_slots(cells, reg.clone())
}

/// 预置的容器集合，物品与方块布局见各常量说明。
pub fn seeded() -> Containers {
    let reg = items();
    let mut all = Containers::new(reg.clone());
    all.insert(CHEST, chest_with(&reg, &[(0, "cobble", 8), (1, "sand", 4)]));
    for pos in [WALLED, FAR, FOREIGN] {
        all.insert(pos, chest_with(&reg, &[(0, "cobble", 2)]));
    }
    all
}

/// 建带箱子的分代存档。`chests` 为 `None` 时不写箱子域（旧存档）。
pub fn make_save(dir: &Path, chests: Option<&Containers>) -> Result<Registry> {
    let bytes = chests.map(|c| c.encode().unwrap());
    make_save_raw(dir, bytes.as_deref(), &[])
}

/// 同上，但箱子域直接给字节（旧版编码、损坏数据），并可追加世界元数据记录。
pub fn make_save_raw(
    dir: &Path,
    chests: Option<&[u8]>,
    records: &[(&str, &str)],
) -> Result<Registry> {
    make_save_placed(dir, chests, records, &[])
}

/// 同上，再额外放几个方块（区块 0,0,0 内）。
pub fn make_save_placed(
    dir: &Path,
    chests: Option<&[u8]>,
    records: &[(&str, &str)],
    extra: &[([i32; 3], &str)],
) -> Result<Registry> {
    let mut blocks = Registry::new();
    for name in [
        "base:stone",
        "base:sand",
        "base:chest",
        "base:furnace",
        "base:drawer_convert",
    ] {
        blocks.register(BlockDef::solid(name, 1)).unwrap();
    }
    let extra: Vec<_> = extra
        .iter()
        .map(|&(at, name)| {
            let id = blocks
                .lookup(name)
                .unwrap_or_else(|| blocks.register(BlockDef::solid(name, 1)).unwrap());
            (at, id)
        })
        .collect();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [(
            "items.names".into(),
            "base:copper_ore,base:iron_ore,base:chest".into(),
        )]
        .into_iter()
        .chain(records.iter().map(|(k, v)| ((*k).into(), (*v).into())))
        .collect(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: (i32, i32, i32), id: BlockId| {
        chunk.set(LocalPos::new(at.0 as u8, at.1 as u8, at.2 as u8), id)
    };
    put((0, 0, 0), STONE);
    for pos in [CHEST, WALLED, FAR] {
        put((pos[0], pos[1], pos[2]), CHEST_BLOCK);
    }
    for x in 0..=5 {
        for y in 0..=4 {
            put((x, y, 2), STONE);
        }
    }
    for &(at, id) in &extra {
        put((at[0], at[1], at[2]), id);
    }
    store.begin_batch();
    store.put(mw_world::ChunkPos::new(0, 0, 0), &chunk);
    let mut foreign = Chunk::default();
    foreign.set(LocalPos::new(15, 1, 0), CHEST_BLOCK);
    store.put(mw_world::ChunkPos::new(-1, 0, 0), &foreign);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 1500 1500 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    if let Some(chests) = chests {
        store.write_state("chests", chests)?;
    }
    store.flush()?;
    Ok(blocks)
}

/// 读盘上的容器域。
pub fn stored(dir: &Path, blocks: &Registry) -> Result<Containers> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    let bytes =
        mw_save::paged_entries::read_records(&mut store, "chests", &mut Default::default())?
            .expect("chests domain");
    Containers::decode(&bytes, items()).map_err(|e| anyhow::anyhow!(e))
}

/// 容器里某物品的总件数；没有该容器为 `None`。
pub fn held(all: &Containers, pos: [i32; 3], item: &str) -> Option<u32> {
    let id = items().id(item)?.0;
    all.get(pos).map(|c| c.count_of(id))
}
