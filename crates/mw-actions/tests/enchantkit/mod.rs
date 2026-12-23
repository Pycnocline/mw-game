//! 铭刻附魔编排层测试共用夹具。
#![allow(dead_code)]

use mw_items::{ItemRegistry, ItemStack};
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{BlockPos, BreakSpec, TerrainRead};
use mw_world::BlockId;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const ME: u64 = 1;
pub const TABLE: [i32; 3] = [0, 64, 0];
pub const FORGE: [i32; 3] = [2, 64, 0];
pub const BASIN: [i32; 3] = [4, 64, 0];

#[derive(Default)]
pub struct FakeTerrain {
    blocks: BTreeMap<BlockPos, String>,
    ids: BTreeMap<String, BlockId>,
    names: Vec<String>,
}

impl FakeTerrain {
    pub fn put(&mut self, pos: BlockPos, name: &str) {
        if !self.ids.contains_key(name) {
            let id = BlockId(self.names.len() as u32 + 1);
            self.names.push(name.to_owned());
            self.ids.insert(name.to_owned(), id);
        }
        self.blocks.insert(pos, name.to_owned());
    }
}

impl TerrainRead for FakeTerrain {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.ids.get(self.blocks.get(&pos)?).copied()
    }
    fn chunk_rev(&self, _chunk: [i32; 3]) -> Option<u64> {
        Some(1)
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        Some(BreakSpec {
            name: self.names.get(block.0.checked_sub(1)? as usize)?.clone(),
            hardness_ms: 1500,
            tool: None,
            min_tier: 0,
            drops: Vec::new(),
            container: None,
        })
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.blocks.contains_key(&pos)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.ids.get(name).copied()
    }
}

pub fn rig(xp: u64) -> (Arc<ItemRegistry>, PlayersState, FakeTerrain) {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let reg = Arc::new(items);
    let mut players = PlayersState::new(reg.clone());
    let mut core = PlayerCore::new(Pose {
        pos: [0.0, 64.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    });
    core.progress.award_xp(xp);
    players.insert(ME, core, 0);

    let mut terrain = FakeTerrain::default();
    terrain.put(TABLE, mw_sandbox::enchant::INSCRIPTION_TABLE);
    terrain.put(FORGE, mw_sandbox::enchant::FUSION_FORGE);
    terrain.put(BASIN, mw_sandbox::enchant::DISENCHANT_BASIN);
    (reg, players, terrain)
}

pub fn put_slot(
    players: &mut PlayersState,
    reg: &ItemRegistry,
    slot: usize,
    key: &str,
    count: u32,
) {
    let mut core = players.core(ME).unwrap().clone();
    core.survival
        .inv
        .set(slot, Some(ItemStack::new(reg.id(key).unwrap(), count)));
    players.insert(ME, core, 0);
}

pub fn put_enchanted(
    players: &mut PlayersState,
    reg: &ItemRegistry,
    slot: usize,
    key: &str,
    data: &mw_enchant::EnchantData,
    extra: Option<(&str, &[u8])>,
) {
    let mut stack = ItemStack::new(reg.id(key).unwrap(), 1);
    if let Some((k, v)) = extra {
        stack = reg.with_entry(stack, k, Some(v.to_vec()));
    }
    stack = reg.with_enchant(stack, Some(data)).unwrap();
    let mut core = players.core(ME).unwrap().clone();
    core.survival.inv.set(slot, Some(stack));
    players.insert(ME, core, 0);
}
