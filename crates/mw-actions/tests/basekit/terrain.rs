//! 内存假地形：坐标到方块的表，所有区块视为已加载，非空气一律实心。
#![allow(dead_code, missing_docs)]

use mw_mod_terrain::{BlockPos, BreakSpec, ContainerKind, TerrainRead, TerrainState, TerrainWrite};
use mw_world::{BlockId, StateInfo, StateKind, ToolKind, AIR, UNBREAKABLE};
use std::collections::BTreeMap;

pub const STONE: BlockId = BlockId(1);
pub const DIRT: BlockId = BlockId(2);
pub const CHEST: BlockId = BlockId(3);
pub const BEDROCK: BlockId = BlockId(4);

/// 半砖族：下半 5、上半 6。
pub const SLAB: BlockId = BlockId(5);
pub const SLAB_TOP: BlockId = BlockId(6);

pub const BIN: BlockId = BlockId(7);
pub const SINK: BlockId = BlockId(8);
pub const FLOWER: BlockId = BlockId(9);
pub const SNOW_LAYER: BlockId = BlockId(10);
const NAMES: [(&str, BlockId); 9] = [
    ("base:disposal_sink", SINK),
    ("base:disposal_bin", BIN),
    ("base:slab", SLAB),
    ("base:stone", STONE),
    ("base:dirt", DIRT),
    ("base:flower", FLOWER),
    ("base:chest", CHEST),
    ("base:bedrock", BEDROCK),
    (mw_world::SNOW_LAYER, SNOW_LAYER),
];

#[derive(Default)]
pub struct Terrain {
    pub blocks: BTreeMap<BlockPos, BlockId>,
    pub state: TerrainState,
}

fn spec(name: &str, ms: u32, tool: Option<ToolKind>, drop: &str) -> BreakSpec {
    BreakSpec {
        name: name.into(),
        hardness_ms: ms,
        tool,
        min_tier: u8::from(tool.is_some()),
        drops: vec![(drop.into(), 1)],
        container: None,
    }
}

impl TerrainRead for Terrain {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.blocks.get(&pos).copied().unwrap_or(AIR))
    }
    fn chunk_rev(&self, chunk: [i32; 3]) -> Option<u64> {
        Some(self.state.rev(chunk))
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        Some(match block {
            STONE => spec("base:stone", 1000, Some(ToolKind::Pickaxe), "cobble"),
            SINK => spec("base:disposal_sink", 100, None, "chest"),
            BIN => spec("base:disposal_bin", 100, None, "chest"),
            DIRT => spec("base:dirt", 300, None, "dirt"),
            FLOWER => spec("base:flower", 0, None, "flower"),
            CHEST => BreakSpec {
                container: Some(ContainerKind::Chest),
                ..spec("base:chest", 500, None, "chest")
            },
            BEDROCK => spec("base:bedrock", UNBREAKABLE, None, "stone"),
            SLAB | SLAB_TOP => spec("base:slab", 300, None, "slab"),
            // 故意塞入同名掉落以验证 brk.rs 也会拦截显式无掉落方块。
            SNOW_LAYER => spec(mw_world::SNOW_LAYER, 0, None, "snow_layer"),
            _ => return None,
        })
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.blocks.get(&pos).is_some_and(|b| *b != AIR)
    }
    fn replaceable(&self, pos: BlockPos) -> bool {
        self.blocks.get(&pos) == Some(&FLOWER)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        NAMES.iter().find(|(n, _)| *n == name).map(|(_, id)| *id)
    }
    fn placed_variant(&self, block: BlockId, face: u8, look: u8) -> Option<BlockId> {
        let state = matches!(block, SLAB | SLAB_TOP).then_some(StateInfo {
            first: SLAB,
            kind: StateKind::Slab,
            index: u8::from(block == SLAB_TOP),
        });
        mw_world::placed_variant(state, block, face, look)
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
