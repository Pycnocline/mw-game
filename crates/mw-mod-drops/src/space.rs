//! 附着空间掉落物环境解析器与带真实地形字段的模块装配入口。
//!
//! 让 `mw-mod-drops` 在不依赖 `mw-space` / `mw-space-store` 的前提下，
//! 由宿主按 `(dim, space, frame)` 与游戏毫秒提供对应舱内体素碰撞面与参考系环境。
use mw_runtime::Coord;

use crate::motion::SimGate;
use crate::system::DropsSystem;
use crate::{install, DROPS_ID};
use mw_drops::{DropEnv, DropLocation, Field};
use mw_runtime::{BuildError, Builder, Module};
use std::sync::Arc;

/// 按空间位置与游戏毫秒提供碰撞表面与参考系物理环境的宿主钩子。
pub trait SpaceResolver: Send + Sync {
    /// 返回指定非普通世界位置在 `now_ms` 时刻的 `(碰撞场, 参考系环境)`。
    /// 返回 `None` 时掉落物按无碰撞、零重力推进年龄与冷却，绝不误落到主世界平面。
    fn resolve(&self, loc: &DropLocation, now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)>;
}

/// 空白零重力空气场：空间暂未加载时仅推进年龄/冷却，绝不碰撞主世界 `Y=0` 平面。
pub(crate) struct VoidAirField;

impl Field for VoidAirField {
    fn solid(&self, _cell: [Coord; 3]) -> bool {
        false
    }

    fn wet(&self, _cell: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 由宿主装配真实地形字段、空间解析器与可选旧档接管的掉落物模块。
///
/// 无论是否安装玩法包，都使用相同的 `120 Hz` 物理步、重力场、碰撞面与库仑摩擦。
pub struct HostDrops {
    fixed: bool,
    legacy: Option<Vec<u8>>,
    field: Option<Arc<dyn Field + Send + Sync>>,
    resolver: Option<Arc<dyn SpaceResolver>>,
    sim_gate: Option<SimGate>,
}

impl HostDrops {
    /// 创建带真实地形字段的掉落物模块（`fixed` 仅控制是否允许刻间采样）。
    pub fn new(fixed: bool, legacy: Option<Vec<u8>>) -> Self {
        Self {
            fixed,
            legacy,
            field: None,
            resolver: None,
            sim_gate: None,
        }
    }

    /// 接入普通世界真实地形/水流碰撞场。
    pub fn with_field(mut self, field: Arc<dyn Field + Send + Sync>) -> Self {
        self.field = Some(field);
        self
    }

    /// 接入附着空间（大环/载具/船舱）碰撞场与参考系环境解析器。
    pub fn with_space_resolver(mut self, resolver: Arc<dyn SpaceResolver>) -> Self {
        self.resolver = Some(resolver);
        self
    }

    /// 接入外部共享的模拟距离门控。
    pub fn with_sim_gate(mut self, gate: SimGate) -> Self {
        self.sim_gate = Some(gate);
        self
    }
}

impl Module for HostDrops {
    fn id(&self) -> &'static str {
        DROPS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut drops = DropsSystem::empty();
        drops.fixed = self.fixed;
        if let Some(field) = &self.field {
            drops.set_field(Arc::clone(field));
        }
        if let Some(resolver) = &self.resolver {
            drops.set_space_resolver(Arc::clone(resolver));
        }
        if let Some(gate) = &self.sim_gate {
            drops.set_sim_gate(gate.clone());
        }
        if let Some(bytes) = &self.legacy {
            drops.load_legacy(bytes).map_err(BuildError::Invalid)?;
        }
        install(b, drops)
    }
}
