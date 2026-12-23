//! 造一份存档：石头平地、小车，另加调用方要的方块。
use super::{chunks, packs, CORE, FLOOR};
use anyhow::{anyhow, Context, Result};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Body, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;
use std::path::Path;

/// 一辆朝北的小车，坐标相对核心。
pub fn car() -> BTreeMap<[i32; 3], &'static str> {
    let mut out = BTreeMap::new();
    for x in -1..=1 {
        for z in -3..=1 {
            out.insert([x, -1, z], "base:planks");
        }
    }
    for x in [-2, 2] {
        for z in [-3, 1] {
            out.insert([x, -1, z], "base:planks");
            out.insert([x, -2, z], "base:vehicle_wheel");
        }
    }
    out.insert([0, 0, -2], "base:vehicle_engine");
    out.insert([0, 0, 0], "base:vehicle_core");
    out
}

pub fn blocks() -> Result<Registry> {
    let mut blocks = Registry::new();
    add_plain(&mut blocks)?;
    Ok(blocks)
}

/// 场地和载具要用、表里还没有的方块。
fn add_plain(blocks: &mut Registry) -> Result<()> {
    let plain = [
        "stone",
        "planks",
        "iron_block",
        "copper_block",
        "glass",
        "chest",
        "furnace",
    ];
    for name in plain.map(|n| format!("base:{n}")) {
        if blocks.lookup(&name).is_some() {
            continue;
        }
        blocks
            .register(BlockDef::solid(&name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    mw_packs::vehicle::register_blocks(blocks).map_err(|e| anyhow!(e))
}

/// 场地方块之外再加上工业机器。
pub fn blocks_with_machines() -> Result<Registry> {
    let mut blocks = Registry::new();
    // 载具部件在方块状态包里，由 `add_plain` 单独登记。
    let ordered = packs().into_iter().filter(|m| m.id != "blocks").collect();
    let plan = mw_runtime::PackPlan { ordered };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    mw_packs::register_machine_bodies(&mut blocks).map_err(|e| anyhow!(e))?;
    add_plain(&mut blocks)?;
    Ok(blocks)
}

pub fn make_save(dir: &Path) -> Result<()> {
    make_save_with(dir, [12, i64::from(FLOOR), 9], &[], None)
}

/// 同上，换出生点，另放几个方块，再给箱子装上东西。
pub fn make_save_with(
    dir: &Path,
    spawn: [i64; 3],
    extra: &[(BlockPos, &str)],
    boxes: Option<Vec<u8>>,
) -> Result<()> {
    write_save(dir, &blocks()?, spawn, extra, boxes)
}

/// 同上，方块表由调用方给。
pub fn write_save(
    dir: &Path,
    blocks: &Registry,
    spawn: [i64; 3],
    extra: &[(BlockPos, &str)],
    boxes: Option<Vec<u8>>,
) -> Result<()> {
    let id = |name: &str| blocks.lookup(name).context("block");
    let mut all: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for c in chunks() {
        let chunk = all.entry(c).or_default();
        if c.y > 0 {
            continue;
        }
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(BlockPos::new(x, FLOOR, z).local(), id("base:stone")?);
            }
        }
    }
    for (d, name) in car() {
        let p = BlockPos::new(CORE[0] + d[0], CORE[1] + d[1], CORE[2] + d[2]);
        // 座椅的正面朝着放它的人，所以朝南的那个变体开起来朝北。
        let block = match name {
            "base:vehicle_core" => blocks.variant(id(name)?, 2).context("facing")?,
            _ => id(name)?,
        };
        all.entry(p.chunk()).or_default().set(p.local(), block);
    }
    for &(p, name) in extra {
        let block = id(name)?;
        all.entry(p.chunk()).or_default().set(p.local(), block);
        // 占好几格的整机，其余各格也摆上。
        let Some(Body::Home(cells)) = blocks.body(block) else {
            continue;
        };
        for cell in cells.iter() {
            let mut ids = (0..blocks.len() as u32).map(BlockId);
            let fill = ids.find(|b| blocks.body(*b) == Some(&Body::Fill(cell.link)));
            let p = p.offset(cell.at);
            let chunk = all.entry(p.chunk()).or_default();
            chunk.set(p.local(), fill.context("filler")?);
        }
    }
    let meta = WorldMeta {
        spawn: Some(spawn),
        records: [(
            "items.names".into(),
            "base:planks,base:cobble,base:copper_ore".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, blocks, meta)?;
    store.begin_batch();
    for (pos, chunk) in &all {
        store.put(*pos, chunk);
    }
    if let Some(bytes) = boxes {
        store.write_state("chests", &bytes)?;
    }
    store.flush()?;
    Ok(())
}
