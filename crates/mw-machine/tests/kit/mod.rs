//! 本目录各集成测试共用的辅助函数。每个测试只用其中几项。
#![allow(dead_code, unused_imports)]

use mw_machine::industry_materials_1::Form;
use mw_machine::industry_materials_1::Run;
use mw_machine::industry_materials_1::Station;
use mw_machine::Block;
use mw_machine::Factory;
use mw_machine::ItemId;
use mw_machine::ItemNames;
use mw_machine::MachineKind;
use mw_machine::MachineView;
use mw_machine::MachinesSave;
use mw_machine::Mode;
use mw_machine::Plant;
use mw_machine::Recipe;
use mw_machine::Status;
use mw_machine::WorldInput;
use mw_machine::DAYLIGHT_MS;
use mw_machine::DAY_MS;
use mw_power::FlowAllocator;
use mw_power::Grid;
use mw_power::GridSpec;
use mw_save::Persist;
use mw_world::BlockDef;
use mw_world::BlockPos;
use mw_world::Chunk;
use mw_world::ChunkPos;
use mw_world::Registry;
use mw_world::World;
use mw_world::AIR;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// 共用辅助：`content`。
pub fn content(rel: &str) -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../mw-content/data")
        .join(rel);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 独立于被测实现的形态份额表（四分之一份）。
pub fn quarters(id: &str) -> u32 {
    match id.strip_prefix("base:").unwrap().split('_').next().unwrap() {
        "powder" | "ingot" | "boule" | "plate" | "slice" => 4,
        "fines" => 1,
        "rod" | "wire" => 2,
        "tube" => 8,
        "gear" => 12,
        other => panic!("未知形态 {other}"),
    }
}

/// 共用辅助：`entry`。
pub fn entry<'a>(shard: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
}

/// 共用辅助：`read`。
pub fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 共用辅助：`make_world_with_chunk`。
pub fn make_world_with_chunk(c: ChunkPos) -> World {
    let mut w = World::new();
    w.insert_chunk(c, Chunk::filled(AIR));
    w.drain_events();
    w
}

/// 共用辅助：`new_factory`。
pub fn new_factory() -> Factory {
    Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ))
}
