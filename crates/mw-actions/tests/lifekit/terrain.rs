//! 内存假地形：带门、床与遗物箱，可把整个区块标为未加载。
#![allow(dead_code, missing_docs)]

use mw_mod_terrain::{
    chunk_of, BlockPos, BreakSpec, ContainerKind, TerrainRead, TerrainState, TerrainWrite,
};
use mw_world::{BlockId, AIR};
use std::collections::{BTreeMap, BTreeSet};

pub const STONE: BlockId = BlockId(1);
pub const BED: BlockId = BlockId(2);
pub const CHEST: BlockId = BlockId(3);
pub const CHEST_IRON: BlockId = BlockId(4);
pub const DOOR_LC: BlockId = BlockId(5);
pub const DOOR_UC: BlockId = BlockId(6);
pub const DOOR_LO: BlockId = BlockId(7);
pub const DOOR_UO: BlockId = BlockId(8);

pub const CAMPFIRE: BlockId = BlockId(9);

const NAMES: [(&str, BlockId); 9] = [
    ("base:campfire", CAMPFIRE),
    ("base:stone", STONE),
    ("base:bed", BED),
    ("base:chest", CHEST),
    ("base:chest_iron", CHEST_IRON),
    ("base:wooden_door_lower_closed", DOOR_LC),
    ("base:wooden_door_upper_closed", DOOR_UC),
    ("base:wooden_door_lower_open", DOOR_LO),
    ("base:wooden_door_upper_open", DOOR_UO),
];

#[derive(Default)]
pub struct Terrain {
    pub blocks: BTreeMap<BlockPos, BlockId>,
    pub state: TerrainState,
    pub unloaded: BTreeSet<[i32; 3]>,
    /// 为真时不登记铁箱，遗物箱退回普通箱。
    pub no_iron: bool,
}

impl Terrain {
    fn loaded(&self, pos: BlockPos) -> bool {
        !self.unloaded.contains(&chunk_of(pos))
    }
}

impl TerrainRead for Terrain {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.loaded(pos)
            .then(|| self.blocks.get(&pos).copied().unwrap_or(AIR))
    }
    fn chunk_rev(&self, chunk: [i32; 3]) -> Option<u64> {
        (!self.unloaded.contains(&chunk)).then(|| self.state.rev(chunk))
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        let (name, _) = NAMES.iter().find(|(_, id)| *id == block)?;
        let chest = matches!(block, CHEST | CHEST_IRON);
        Some(BreakSpec {
            name: (*name).into(),
            hardness_ms: 500,
            tool: None,
            min_tier: 0,
            drops: Vec::new(),
            container: chest.then_some(ContainerKind::Chest),
        })
    }
    /// 开着的门可以穿过，其余非空气都实心。
    fn solid(&self, pos: BlockPos) -> bool {
        self.blocks
            .get(&pos)
            .is_some_and(|b| *b != AIR && *b != DOOR_LO && *b != DOOR_UO)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        if self.no_iron && name == "base:chest_iron" {
            return None;
        }
        NAMES.iter().find(|(n, _)| *n == name).map(|(_, id)| *id)
    }
}

impl TerrainWrite for Terrain {
    fn set(&mut self, pos: BlockPos, block: BlockId) {
        if block == AIR {
            self.blocks.remove(&pos);
        } else {
            self.blocks.insert(pos, block);
        }
    }
}
