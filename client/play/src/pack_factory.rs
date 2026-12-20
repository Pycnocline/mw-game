//! 玩法包工厂：按维度实例各造一份全新的玩法包，维度之间不共享任何包内状态。
//!
//! 对应 `docs/design/foundation/dimensions.md` 第 9 节第 4 步。工厂只保存「开哪些包」
//! 和「如何造额外包」，不持有任何包实例；每次 [`PackFactory::config_for`] 都返回独立的
//! [`PackConfig`]。维度标识暂用 `命名空间:名称` 字符串，等 `DimensionId` 落地后再收窄类型。

use crate::pack::{GameplayPack, PackConfig};
use std::sync::Arc;

type PackCtor = Arc<dyn Fn() -> Box<dyn GameplayPack> + Send + Sync>;

/// 额外玩法包的构造函数；每次调用必须返回全新、互不共享状态的实例。
#[derive(Clone)]
pub struct PackCtorFn(PackCtor);

impl PackCtorFn {
    /// 包装一个构造闭包。
    pub fn new(f: impl Fn() -> Box<dyn GameplayPack> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }
}

/// 可克隆、可跨线程共享的玩法包装配配方。
#[derive(Clone)]
pub struct PackFactory {
    flags: [bool; 5],
    extras: Vec<PackCtorFn>,
}

impl PackFactory {
    /// 按显式开关构造，不含额外包。顺序与 [`PackConfig::from_flags`] 相同。
    pub fn from_flags(
        enable_factory: bool,
        enable_vault: bool,
        enable_farm: bool,
        enable_husbandry: bool,
        enable_combat: bool,
    ) -> Self {
        Self {
            flags: [
                enable_factory,
                enable_vault,
                enable_farm,
                enable_husbandry,
                enable_combat,
            ],
            extras: Vec::new(),
        }
    }

    /// 与 [`PackConfig::default`] 一致：编译期已启用的内置包全开。
    pub fn builtin() -> Self {
        let d = PackConfig::default();
        Self::from_flags(
            d.enable_factory,
            d.enable_vault,
            d.enable_farm,
            d.enable_husbandry,
            d.enable_combat,
        )
    }

    /// 取一份配置里的内置开关；额外包由宿主另行用 [`Self::with_pack`] 登记。
    pub(crate) fn flags_of(config: &PackConfig) -> Self {
        Self::from_flags(
            config.enable_factory,
            config.enable_vault,
            config.enable_farm,
            config.enable_husbandry,
            config.enable_combat,
        )
    }

    /// 只含基础沙盒，不含任何内置或额外包。
    pub fn sandbox_only() -> Self {
        Self::from_flags(false, false, false, false, false)
    }

    /// 追加一个额外包的构造函数，返回自身以便链式调用。
    pub fn with_pack(mut self, ctor: PackCtorFn) -> Self {
        self.extras.push(ctor);
        self
    }

    /// 为给定维度造一份全新的包配置：内置包由挂载阶段按开关创建，额外包由构造函数创建。
    ///
    /// 同一维度重复调用也得到互相独立的实例；是否复用某个维度的实例由调用方（宿主）决定。
    pub fn config_for(&self, dimension: &str) -> PackConfig {
        debug_assert!(!dimension.is_empty(), "维度标识不能为空");
        let [f, v, fa, h, c] = self.flags;
        let mut cfg = PackConfig::from_flags(f, v, fa, h, c);
        cfg.packs = self.extras.iter().map(|ctor| (ctor.0)()).collect();
        cfg
    }
}
