//! 独立服务端首次开服时建新世界：只写一份含方块表、出生点和生成器钉选的空存档，
//! 地形在有人走到时现生成。记录与单机新建的世界一致，存档可以直接拿回单机打开。

use super::block_table;
use anyhow::{anyhow, ensure, Context, Result};
use mw_pack_host::{profile_packs, ACTIVE_KEY};
use mw_packs::BlockStage;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{resolve_packs, PackPlan, SavedPacks, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY};
use mw_sandbox::opening::{NEAR_ORES, STARTER_ORES};
use mw_save::{DirStore, WorldMeta};
use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::guarantee::{GuaranteePreset, NearOre};
use mw_worldgen::versioning::{write_pin, GeneratorPin, DEFAULT_PRESET};
use mw_worldgen::StarterOre;
use mw_worldgen::{encode_overrides, new_world_with, Palette, SerialDispatch, SpawnPreset};
use std::path::Path;

/// 单机默认不开的玩法包，新世界也不开。
const NOT_IN_GAME: [&str; 2] = ["culture", "research"];

/// 新世界的方块表：按单机开局的装配顺序登记，再补上只有服务端认识的几种。
fn block_registry(plan: &PackPlan) -> Result<Registry, String> {
    let packs = mw_packs::builtin();
    let mut blocks = Registry::new();
    Palette::register(&mut blocks)?;
    packs.register_blocks_at(plan, BlockStage::Foundation, &mut blocks)?;
    mw_sandbox::doors::register_door_blocks(&mut blocks)?;
    mw_sandbox::bed::register_bed_block(&mut blocks)?;
    mw_sandbox::charge::register_charge_blocks(&mut blocks)?;
    mw_sandbox::hopper::register_hopper_blocks(&mut blocks)?;
    mw_sandbox::crafter::register_crafter_block(&mut blocks)?;
    mw_sandbox::construction::register_construction_blocks(&mut blocks)?;
    mw_sandbox::rail::register_rail_blocks(&mut blocks)?;
    mw_circuit::register_blocks(&mut blocks)?;
    mw_sandbox::campfire::register_campfire_blocks(&mut blocks)?;
    mw_sandbox::casting_bed::register_casting_blocks(&mut blocks)?;
    packs.register_blocks_at(plan, BlockStage::Structures, &mut blocks)?;
    packs.ensure_blocks(plan, &mut blocks)?;
    packs.register_blocks_at(plan, BlockStage::Tail, &mut blocks)?;
    mw_voyage::blocks::register_blocks(&mut blocks)?;
    let extra = block_table::build_reference()?;
    for index in 0..extra.len() {
        if let Some(def) = extra.def(BlockId(index as u32)) {
            if blocks.lookup(&def.name).is_none() {
                blocks.register(def.clone()).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(blocks)
}

/// 在 `dir` 建一个按 `seed` 生成的新世界，返回出生点。`dir` 里已有世界时报错。
pub fn create_world(dir: &Path, seed: i64) -> Result<[i64; 3]> {
    ensure!(
        !dir.join("world.txt").exists(),
        "{} already holds a world",
        dir.display()
    );
    let manifests = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| !NOT_IN_GAME.contains(&m.id))
        .collect::<Vec<_>>();
    let plan =
        resolve_packs(ENGINE_VERSION, &manifests).map_err(|e| anyhow!("pack plan: {e:?}"))?;
    let blocks = block_registry(&plan).map_err(anyhow::Error::msg)?;
    let mut scratch = Registry::new();
    let palette = Palette::register(&mut scratch).map_err(anyhow::Error::msg)?;
    let near = NEAR_ORES.map(|(block, radius)| NearOre {
        block: block.to_owned(),
        radius,
    });
    let search = |near_ores| {
        new_world_with(
            seed,
            palette.clone(),
            &SpawnPreset::default(),
            &GuaranteePreset {
                near_ores,
                starter_ores: STARTER_ORES
                    .map(|(block, distance)| StarterOre {
                        block: block.to_owned(),
                        distance,
                    })
                    .to_vec(),
                ..GuaranteePreset::default()
            },
            1,
            &SerialDispatch,
        )
    };
    // 个别种子附近凑不齐这些矿，从表头起逐项放宽。
    let world = (1..=near.len())
        .fold(search(near.to_vec()), |found, skip| {
            found.or_else(|_| search(near[skip..].to_vec()))
        })
        .map_err(|e| anyhow!("no spawn point after {} candidates", e.candidates))?;
    let spawn = [world.spawn.x, world.spawn.y, world.spawn.z].map(i64::from);
    let mut meta = WorldMeta {
        seed,
        spawn: Some(spawn),
        ..WorldMeta::default()
    };
    meta.records
        .insert("overrides".into(), encode_overrides(&world.overrides));
    let pin = GeneratorPin {
        preset: DEFAULT_PRESET.to_owned(),
        ..GeneratorPin::default()
    };
    write_pin(&mut meta.records, &pin);
    let profile = WorldProfile {
        packs: profile_packs(&plan),
        ..WorldProfile::default()
    };
    let packs = SavedPacks::from_plan(&plan).encode_text();
    meta.records.insert(RECORD_KEY.into(), profile.encode());
    meta.records
        .insert(SAVED_PACKS_RECORD_KEY.into(), packs.clone());
    meta.records.insert(ACTIVE_KEY.into(), packs);
    DirStore::create(dir.to_path_buf(), &blocks, meta).context("write new world")?;
    Ok(spawn)
}
