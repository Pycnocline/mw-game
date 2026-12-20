use crate::config::PlayerConfig;
use crate::ray::Hit;
use crate::voxel::VoxelView;
use glam::IVec3;
use mw_world::MiningTool;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MiningEvent {
    Idle,
    /// 正在挖，`fraction` 为 0..1。
    Progress {
        cell: IVec3,
        fraction: f32,
    },
    /// 挖开，由世界写入者确认并移除。
    Break(IVec3),
}

/// 按住攻击键的挖掘进度。换目标或松手即清零，挖开后有重复间隔。
#[derive(Clone, Debug, Default)]
pub struct Mining {
    cell: Option<IVec3>,
    progress: f32,
    cooldown: f32,
    total: f32,
}

impl Mining {
    /// 正在挖的格与进度 0..1。没有进度时为 `None`。
    pub fn current(&self) -> Option<(IVec3, f32)> {
        let cell = self.cell?;
        (self.progress > 0.0 && self.total > 0.0)
            .then(|| (cell, (self.progress / self.total).min(1.0)))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        cfg: &PlayerConfig,
        target: Option<&Hit>,
        held: bool,
        instant: bool,
        tool: Option<MiningTool>,
        dt: f32,
    ) -> MiningEvent {
        self.cooldown = (self.cooldown - dt).max(0.0);
        let secs = target.filter(|_| held).and_then(|h| {
            let base = v.break_seconds(h.cell)?;
            if instant {
                return Some((h.cell, 0.0));
            }
            let base_ms = (base.max(0.0) * 1000.0).round() as u32;
            let eff_ms = mw_world::effective_break_ms(base_ms, v.harvest_req(h.cell), tool)?;
            Some((h.cell, eff_ms as f32 / 1000.0))
        });
        let Some((cell, secs)) = secs else {
            self.cell = None;
            self.progress = 0.0;
            if instant && !held {
                // 松开再按，第一下立刻生效。
                self.cooldown = 0.0;
            }
            return MiningEvent::Idle;
        };
        self.total = secs;
        if self.cell != Some(cell) {
            self.cell = Some(cell);
            self.progress = 0.0;
        }
        if self.cooldown > 0.0 {
            return MiningEvent::Idle;
        }
        self.progress += dt;
        if self.progress >= secs.max(0.0) {
            self.progress = 0.0;
            self.cooldown = if instant {
                cfg.creative_break_delay
            } else {
                cfg.break_repeat_delay
            };
            return MiningEvent::Break(cell);
        }
        MiningEvent::Progress {
            cell,
            fraction: self.progress / secs,
        }
    }
}

/// 裂纹贴图阶段 0..=9。
pub fn crack_stage(fraction: f32) -> u8 {
    (fraction.clamp(0.0, 0.999) * 10.0) as u8
}
