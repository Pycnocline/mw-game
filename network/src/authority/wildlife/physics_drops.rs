//! 物理步自然枯萎树叶与剪刀专属植物失去支撑后的概率掉落结算；自 `physics.rs` 拆分以控制单文件规模。

use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_mod_physics::Pos;
use mw_world::BlockId;

impl AuthorityState {
    /// 自然枯萎的树叶按坐标只结算一次树苗概率掉落；剪刀专属植物失去支撑时只给常规与概率产物。
    /// 经 `writers::LEAVES` 与 `land_spoil_as` 入交接日志并核对容量，避免与 `player: 0` 冲突。
    pub(super) fn spawn_leaf_decay_drops(
        &mut self,
        decayed: &[(Pos, BlockId)],
        broke: &[(Pos, BlockId)],
    ) -> Result<()> {
        if decayed.is_empty() && broke.is_empty() {
            return Ok(());
        }
        if self.world.revision(mw_mod_drops::DROPS_ID).is_none() {
            return Ok(());
        }
        let mut to_spawn: Vec<(Pos, &'static str)> = Vec::new();
        {
            let items = self.players.registry();
            for &(p, block) in decayed {
                if let Some(name) = self.block_names.get(block.0 as usize) {
                    if let Some(sapling) = mw_sandbox::mapping::bonus_drop(items, name, p) {
                        to_spawn.push((p, sapling));
                    }
                }
            }
            for &(p, block) in broke {
                if let Some(name) = self.block_names.get(block.0 as usize) {
                    if mw_sandbox::mapping::is_shears_harvest(name) {
                        if let Some(base) = mw_sandbox::mapping::clear_drop(items, name) {
                            to_spawn.push((p, base));
                        }
                        if let Some(bonus) = mw_sandbox::mapping::bonus_drop(items, name, p) {
                            to_spawn.push((p, bonus));
                        }
                    }
                }
            }
        }
        for (p, key) in to_spawn {
            let Some(item) = crate::authority::death_scatter::table_index(
                self,
                &mw_runtime::action::ResKey::plain(key),
            ) else {
                continue;
            };
            self.land_spoil_as(crate::authority::writers::LEAVES, p, (item, 1))?;
        }
        Ok(())
    }
}
