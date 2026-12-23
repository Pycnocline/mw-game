//! 宿主装上的超分算法：装上就代替内置的几种，出任何问题都撤掉、回到内置的，并记下原因。

use super::Stage;
use crate::upscale::Upscaler;
use std::sync::Arc;
use wgpu::{Device, Queue};

/// 造一个超分算法；参数里的布尔值表示场景颜色是不是线性亮度，最后一项是建好的通用超分
/// （设备用不了时为原因），在通用结果上做文章的算法拿它当第一步。在后台编译线程上调用。
pub type UpscalerFactory =
    Arc<dyn Fn(&Device, &Queue, bool, General) -> Result<Box<dyn Upscaler>, String> + Send + Sync>;

/// 交给宿主算法的通用超分。
pub type General = Result<Box<dyn Upscaler>, String>;

#[derive(Default)]
pub(super) struct External {
    pub factory: Option<UpscalerFactory>,
    /// 上一个装上的算法为什么被撤掉。
    pub problem: Option<String>,
}

impl Stage {
    /// 装上或撤掉宿主的超分算法；当场重新编译，期间画面照常。时域超分没开时不起作用。
    pub fn set_upscaler(&mut self, factory: Option<UpscalerFactory>) {
        self.external = External {
            factory,
            problem: None,
        };
        self.refused = None;
        self.restart();
    }

    /// 宿主装上的算法为什么没在用；`None` 表示没出过问题。
    pub fn upscaler_problem(&self) -> Option<&str> {
        self.external.problem.as_deref()
    }

    /// 本帧是不是宿主装上的算法在放大。
    pub fn external_active(&self) -> bool {
        matches!(&self.temporal, super::Temporal::Ready(kit) if kit.external)
            && self.targets.temporal.is_some()
    }

    /// 宿主的算法出错：撤掉它。返回有没有可撤的。
    pub(super) fn drop_external(&mut self, why: &str) -> bool {
        if self.external.factory.take().is_none() {
            return false;
        }
        eprintln!("装上的超分用不了，改回内置的：{why}");
        self.external.problem = Some(why.to_string());
        self.restart();
        true
    }
}
