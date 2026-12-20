//! 把物理域系统接入世界底座的模块。

use crate::{PhysicsSystem, PHYSICS_ID};
use mw_runtime::{BuildError, Builder, Module};

/// 物理域模块，登记 `base:physics` 系统。
#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsModule;

impl Module for PhysicsModule {
    fn id(&self) -> &'static str {
        PHYSICS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(PhysicsSystem::new())
    }
}
