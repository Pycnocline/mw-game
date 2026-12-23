//! 生物死亡残影时间线：0–0.4 s 侧倒 90° 并保持满强度红闪，0.4–1.0 s 保持倒地下沉缩小，
//! 1.0 s 结束时输出烟团位置供 `FxEvent::ActorDeath`（#2609）发射。

use mw_runtime::{ActorRecord, ActorSpec};
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};

/// 侧倒到底用时（毫秒）。
pub const DEATH_TOPPLE_MS: u64 = 400;
/// 死亡期间保持满强度乘色变红的用时（毫秒）。
pub const DEATH_FLASH_MS: u64 = 400;
/// 死亡残影总时长（毫秒）。
pub const DEATH_TOTAL_MS: u64 = 1_000;
/// 淡出阶段竖直下沉总量（格）。
pub const DEATH_SINK: f32 = 0.3;
/// 淡出阶段缩小总量（不透明顶点无透明通道，以缩小配合下沉模拟消失）。
pub const DEATH_SHRINK: f32 = 0.85;

/// 根据死亡已过毫秒数计算残影姿态；超过 [`DEATH_TOTAL_MS`] 返回 `None`。
pub(crate) fn death_pose(elapsed_ms: u64) -> Option<Tip> {
    if elapsed_ms >= DEATH_TOTAL_MS {
        return None;
    }
    if elapsed_ms <= DEATH_TOPPLE_MS {
        let part = elapsed_ms as f32 / DEATH_TOPPLE_MS as f32;
        return Some(Tip {
            lean: 0.0,
            roll: part * part * FRAC_PI_2,
            sink: 0.0,
            shrink: 0.0,
        });
    }
    let fade = (elapsed_ms - DEATH_TOPPLE_MS) as f32 / (DEATH_TOTAL_MS - DEATH_TOPPLE_MS) as f32;
    Some(Tip {
        lean: 0.0,
        roll: FRAC_PI_2,
        sink: DEATH_SINK * fade,
        shrink: DEATH_SHRINK * fade,
    })
}

/// 从权威台账记录构造残影渲染实例。
pub(crate) fn render_instance(
    rec: &ActorRecord,
    kind_name: String,
    spec: &ActorSpec,
) -> ActorRenderInstance {
    ActorRenderInstance {
        id: rec.id,
        kind_name,
        pos: rec.pose.pos_mm.map(|v| v as f32 / 1_000.0),
        yaw: (rec.pose.yaw_mdeg as f32 / 1_000.0).to_radians(),
        half_width: spec.half_width_mm as f32 / 1_000.0,
        height: spec.height_mm as f32 / 1_000.0,
    }
}

/// 仅记录已确认死亡的生物残影（卸载或单纯挨打不入表）。
#[derive(Default)]
pub(crate) struct DyingMap {
    entries: BTreeMap<u64, (Instant, ActorRenderInstance)>,
}

impl DyingMap {
    pub(crate) fn start(&mut self, id: u64, seen: ActorRenderInstance, now: Instant) {
        self.entries.insert(id, (now, seen));
    }

    pub(crate) fn forget(&mut self, id: u64) {
        self.entries.remove(&id);
    }

    pub(crate) fn hurt_intensity(&self, id: u64, now: Instant) -> f32 {
        self.entries.get(&id).map_or(0.0, |(at, _)| {
            let ms = now.saturating_duration_since(*at).as_millis() as u64;
            if ms < DEATH_FLASH_MS {
                1.0
            } else {
                0.0
            }
        })
    }

    /// 清理已播完 1.0 s 的残影，并返回其身体中心坐标供烟团事件发射。
    pub(crate) fn prune_finished(&mut self, now: Instant) -> Vec<[f32; 3]> {
        let mut done = Vec::new();
        let total = Duration::from_millis(DEATH_TOTAL_MS);
        self.entries.retain(|_, (at, seen)| {
            if now.saturating_duration_since(*at) >= total {
                done.push([seen.pos[0], seen.pos[1] + seen.height * 0.4, seen.pos[2]]);
                false
            } else {
                true
            }
        });
        done
    }

    pub(crate) fn falling_at(
        &self,
        now: Instant,
        is_alive: impl Fn(u64) -> bool,
    ) -> Vec<(ActorRenderInstance, Tip)> {
        self.entries
            .iter()
            .filter(|(id, _)| !is_alive(**id))
            .filter_map(|(_, (at, seen))| {
                let ms = now.saturating_duration_since(*at).as_millis() as u64;
                let tip = death_pose(ms)?;
                Some((seen.clone(), tip))
            })
            .collect()
    }
}
