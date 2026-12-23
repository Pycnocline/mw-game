//! 掉落物模拟距离门控与 120 Hz 运动推进：分离自 `system.rs` 以控制单文件规模。
use mw_runtime::Coord;

use crate::space::VoidAirField;
use crate::{DropEnv, DropLocation, DropsSystem};
use mw_drops::Field;
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

/// 线程安全的掉落物有效模拟区块集合；为 `None` 时推进全部已加载掉落物。
#[derive(Clone, Debug, Default)]
pub struct SimGate(Arc<RwLock<Option<BTreeSet<[Coord; 3]>>>>);

impl SimGate {
    /// 创建一个默认不限制范围的模拟门控。
    pub fn new() -> Self {
        Self::default()
    }

    /// 更新当前允许推进物理积分与合并的区块集合；`None` 表示不限制。
    pub fn set_active(&self, active: Option<BTreeSet<[Coord; 3]>>) {
        if let Ok(mut guard) = self.0.write() {
            *guard = active;
        }
    }

    /// 读取当前有效模拟区块集合快照。
    pub fn snapshot(&self) -> Option<BTreeSet<[Coord; 3]>> {
        self.0.read().ok().and_then(|guard| guard.clone())
    }
}

struct FlatField {
    ground_y: Coord,
}

impl Field for FlatField {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        cell[1] <= self.ground_y
    }

    fn wet(&self, _cell: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

impl DropsSystem {
    /// 绑定外部共享的模拟距离门控；未绑定时推进全部掉落物。
    pub fn set_sim_gate(&mut self, gate: SimGate) {
        self.sim_gate = Some(gate);
    }

    /// 物理步统一对齐决策 0011 有理 120 Hz（6 步 = 50 ms），与玩法包安装与否无关。
    /// 若绑定了 [`SimGate`] 且其值为 `Some(active)`，范围外掉落物保持可见、不老化、不积分且不合并。
    pub(crate) fn motion(&mut self, from_ms: u64, to_ms: u64) {
        if self.drops.is_empty() || to_ms <= from_ms {
            return;
        }
        let active = self.sim_gate.as_ref().and_then(SimGate::snapshot);
        let frame = |ms| u128::from(ms) * 3 / 25;
        let (f0, f1) = (frame(from_ms), frame(to_ms));
        let steps = f1 - f0;
        let dt = 1.0 / 120.0;
        let flat = FlatField {
            ground_y: self.ground_y,
        };
        let overworld_field: &dyn Field = self.field.as_deref().unwrap_or(&flat);
        let (items, fallback) = (self.items.as_deref(), self.max_stack);
        let limit = |item: u32| match items {
            Some(r) if (item as usize) < r.len() => r.max_stack(mw_items::ItemId(item)),
            _ => fallback,
        };
        let env = DropEnv::overworld(self.drops.params.gravity, self.drops.params.terminal);
        let locs: BTreeSet<DropLocation> = self
            .drops
            .iter()
            .map(|d| self.drops.location_of(d.id))
            .collect();
        let zero_env = DropEnv::vacuum(mw_drops::FrameSample::stationary(0, [0.0; 3]));
        let void_air = VoidAirField;
        let chunk_active = |c: [Coord; 3]| active.as_ref().is_none_or(|set| set.contains(&c));
        for step in 0..steps {
            let step_ms = ((f0 + step + 1) * 25).div_ceil(3) as u64;
            for loc in &locs {
                if loc.is_overworld() {
                    self.drops.tick_in_chunks(
                        loc,
                        dt,
                        &env,
                        overworld_field,
                        &limit,
                        &chunk_active,
                    );
                } else if let Some((field, senv)) = self
                    .space_resolver
                    .as_ref()
                    .and_then(|r| r.resolve(loc, step_ms))
                {
                    self.drops.tick_in_chunks(
                        loc,
                        dt,
                        &senv,
                        field.as_ref(),
                        &limit,
                        &chunk_active,
                    );
                } else {
                    self.drops
                        .tick_in_chunks(loc, dt, &zero_env, &void_air, &limit, &chunk_active);
                }
            }
            if self.drops.is_empty() {
                break;
            }
        }
    }
}
