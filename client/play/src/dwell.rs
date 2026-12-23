//! 单机停留留存接线：复用 `mw_world::DwellTracker`，按整数游戏时间毫秒推进。
//!
//! 留存区块仅调用 [`mw_world::World::mark_modified`] 纳入待落盘集合，
//! 不触发网格重建、光照重算或方块变更事件；未达阈值计时表仅存会话内存。

use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_save::DirStore;
use mw_world::dwell::{decode_threshold_ms, encode_threshold_ms, RECORD_KEY};
use mw_world::{BlockPos, ChunkPos, DEFAULT_DWELL_MS};

/// 从存档元数据读取停留留存阈值（毫秒）；无存档或未设置时返回默认值 [`DEFAULT_DWELL_MS`]。
pub(crate) fn read_threshold(saving: Option<&Saving>) -> u64 {
    let Some(saving) = saving else {
        return DEFAULT_DWELL_MS;
    };
    saving
        .with_store(|s| s.meta().records.get(RECORD_KEY).cloned())
        .and_then(|raw| decode_threshold_ms(&raw))
        .unwrap_or(DEFAULT_DWELL_MS)
}

/// 在存档批次内按需更新停留阈值记录；与当前元数据一致时不写入。
pub(crate) fn stage_threshold(store: &mut DirStore, threshold_ms: u64) -> Result<(), String> {
    let desired = encode_threshold_ms(threshold_ms);
    if store.meta().records.get(RECORD_KEY) == desired.as_ref() {
        return Ok(());
    }
    store
        .update_meta(|m| match desired {
            Some(val) => {
                m.records.insert(RECORD_KEY.into(), val);
            }
            None => {
                m.records.remove(RECORD_KEY);
            }
        })
        .map_err(|e| format!("{RECORD_KEY}：{e}"))
}

impl VoxelGame {
    /// 当前会话的停留留存阈值（毫秒）。`0` 表示禁用。
    pub fn dwell_retain_ms(&self) -> u64 {
        self.dwell.threshold_ms()
    }

    /// 设置当前会话的停留留存阈值（毫秒），随下次存档写入世界元数据。`0` 表示禁用。
    pub fn set_dwell_retain_ms(&mut self, threshold_ms: u64) {
        self.dwell.set_threshold_ms(threshold_ms);
    }

    /// 推进单机停留留存计时（仅接受整数游戏时间增量，暂停时 `dt_ms == 0` 不累计）。
    pub(crate) fn step_dwell(&mut self, dt_ms: u64) {
        if dt_ms == 0 || self.dwell.threshold_ms() == 0 {
            return;
        }
        let pos = self.player.body.pos;
        if !pos.is_finite() {
            return;
        }
        let center = BlockPos::new(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        )
        .chunk();
        let dim = self.dims.active().as_str();
        let newly: Vec<ChunkPos> = {
            let world = self.dim.streamer.world();
            self.dwell
                .advance_loaded(dim, &[center], dt_ms, |p| world.is_loaded(p))
        };
        if newly.is_empty() {
            return;
        }
        let world = self.dim.streamer.world_mut();
        for chunk in newly {
            world.mark_modified(chunk);
        }
    }
}
