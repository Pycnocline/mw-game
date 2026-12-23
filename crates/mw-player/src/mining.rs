use crate::cell::CellVec;
use crate::config::PlayerConfig;
use crate::ray::Hit;
use crate::voxel::VoxelView;
use mw_world::MiningTool;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MiningEvent {
    Idle,
    /// 正在挖，`fraction` 为 0..1。
    Progress {
        cell: CellVec,
        fraction: f32,
    },
    /// 挖开，由世界写入者确认并移除。
    Break(CellVec),
}

/// 按住攻击键的挖掘进度。换目标、换工具或松手即清零，挖开后有重复间隔。
#[derive(Clone, Debug, Default)]
pub struct Mining {
    cell: Option<CellVec>,
    tool: Option<MiningTool>,
    progress: f32,
    cooldown: f32,
    total: f32,
}

impl Mining {
    /// 正在挖的格与进度 0..1。没有进度时为 `None`。
    pub fn current(&self) -> Option<(CellVec, f32)> {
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
            self.tool = None;
            self.progress = 0.0;
            if instant && !held {
                // 松开再按，第一下立刻生效。
                self.cooldown = 0.0;
            }
            return MiningEvent::Idle;
        };
        self.total = secs;
        if self.cell != Some(cell) || self.tool != tool {
            self.cell = Some(cell);
            self.tool = tool;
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

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{HarvestReq, ToolKind};

    struct RockView;

    impl VoxelView for RockView {
        fn medium(&self, _c: CellVec) -> crate::voxel::Medium {
            crate::voxel::Medium::Solid
        }
        fn break_seconds(&self, _c: CellVec) -> Option<f32> {
            Some(1.0)
        }
        fn harvest_req(&self, _c: CellVec) -> Option<HarvestReq> {
            Some(HarvestReq {
                kind: ToolKind::Pickaxe,
                min_tier: 2,
            })
        }
    }

    #[test]
    fn swapping_tool_mid_mine_resets_progress() {
        let cfg = PlayerConfig::default();
        let hit = Hit {
            cell: CellVec::new(0, 1, 2),
            normal: CellVec::NEG_Z,
            distance: 1.5,
        };
        let fast = Some(MiningTool {
            kind: ToolKind::Pickaxe,
            tier: 3,
            speed_pct: 500,
        });
        let weak = Some(MiningTool {
            kind: ToolKind::Pickaxe,
            tier: 1,
            speed_pct: 200,
        });
        let mut m = Mining::default();
        // 先用高速铁镐挖到 90%。
        assert!(matches!(
            m.update(&RockView, &cfg, Some(&hit), true, false, fast, 0.18),
            MiningEvent::Progress { .. }
        ));
        assert!(m.current().unwrap().1 > 0.8);
        // 换到不合格木镐后进度必须清零，并按惩罚时长重新计。
        assert!(matches!(
            m.update(&RockView, &cfg, Some(&hit), true, false, weak, 0.05),
            MiningEvent::Progress { fraction, .. } if fraction < 0.05
        ));
        // 换回合格工具同样清零，不能借用先前进度瞬破。
        assert!(matches!(
            m.update(&RockView, &cfg, Some(&hit), true, false, fast, 0.05),
            MiningEvent::Progress { fraction, .. } if fraction < 0.3
        ));
        // 松手取消清零。
        assert_eq!(
            m.update(&RockView, &cfg, Some(&hit), false, false, fast, 0.01),
            MiningEvent::Idle
        );
        assert!(m.current().is_none());
    }
}
