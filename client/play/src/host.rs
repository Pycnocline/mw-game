//! 界面可读目录和本地模拟的边界。远程局不建立 LocalWorld、阶段调度或可写命令表。
use crate::{
    base_state::BaseState,
    pack::PackConfig,
    production::{Frame, PlayState},
};
use mw_runtime::{local::LocalWorld, CommandError, RawCmd, Receipt, Stage, StateStore};
use mw_world::Registry;
use std::time::Duration;

pub(crate) enum Host {
    Local(Box<LocalWorld<PlayState>>),
    Remote(Box<PlayState>),
}
impl Host {
    pub(crate) fn remote(registry: &Registry, config: PackConfig) -> Result<Self, String> {
        let (items, recipes) = crate::registry_setup::build_catalog(
            config.enable_factory,
            config.enable_vault,
            &config.packs,
            &[],
        )
        .map_err(|e| format!("物品表：{e:?}"))?;
        Ok(Self::Remote(Box::new(PlayState {
            base: BaseState::open(registry, items, recipes, None)?,
            actions: Default::default(),
            #[cfg(feature = "factory")]
            factory: None,
            #[cfg(feature = "factory")]
            beat: Default::default(),
            settled: Default::default(),
            #[cfg(feature = "vault")]
            vault: None,
            packs: config.packs,
            unreadable: Default::default(),
            #[cfg(feature = "factory")]
            models: crate::plates::Models::open_remote(registry),
        })))
    }
    fn local(&self) -> Option<&LocalWorld<PlayState>> {
        match self {
            Self::Local(local) => Some(local),
            Self::Remote(_) => None,
        }
    }
    fn local_mut(&mut self) -> Option<&mut LocalWorld<PlayState>> {
        match self {
            Self::Local(local) => Some(local),
            Self::Remote(_) => None,
        }
    }
    pub fn state(&self) -> &PlayState {
        match self {
            Self::Local(local) => local.state(),
            Self::Remote(catalog) => catalog,
        }
    }
    /// 远程局的整体模型登记表；单机和没有整板外观的注册表没有。
    #[cfg(feature = "factory")]
    pub(crate) fn remote_models(&mut self) -> Option<&mut crate::plates::Models> {
        match self {
            Self::Remote(state) => state.models.as_mut(),
            Self::Local(_) => None,
        }
    }
    pub fn edit(&mut self, id: &str) -> Option<&mut PlayState> {
        self.local_mut()?.edit(id)
    }
    pub fn now_ms(&self) -> u64 {
        self.local().map_or(0, LocalWorld::now_ms)
    }
    pub fn revision(&self, id: &str) -> Option<u64> {
        self.local()?.revision(id)
    }
    pub fn enabled_modules(&self) -> Vec<String> {
        self.local()
            .map_or_else(Vec::new, LocalWorld::enabled_modules)
    }
    pub fn disable(&mut self, id: &str) -> Result<(), String> {
        self.local_mut()
            .ok_or("远程局不能停用服务端模块")?
            .disable(id)
    }
    pub fn preview_interval(&self, elapsed: Duration) -> mw_runtime::local::Interval {
        self.local()
            .map_or(mw_runtime::local::Interval { from: 0, to: 0 }, |world| {
                world.preview_interval(elapsed)
            })
    }
    pub fn advance(&mut self, elapsed: Duration, frame: &mut Frame<'_>) {
        if let Some(local) = self.local_mut() {
            local.advance(elapsed, frame);
        }
    }
    /// 同 [`Self::advance`]，只运行 `keep` 选中的回调，供停放维度追赶全局时钟。
    pub fn advance_where(
        &mut self,
        elapsed: Duration,
        frame: &mut Frame<'_>,
        keep: impl Fn(&str, Stage) -> bool,
    ) {
        if let Some(local) = self.local_mut() {
            local.advance_where(elapsed, frame, keep);
        }
    }
    /// 不足一毫秒的时钟余量；远程局没有本地时钟，恒为 0。
    pub fn remainder_ns(&self) -> u32 {
        self.local().map_or(0, LocalWorld::remainder_ns)
    }
    pub fn set_remainder_ns(&mut self, ns: u32) -> bool {
        self.local_mut().is_some_and(|w| w.set_remainder_ns(ns))
    }
    pub fn submit(&mut self, cmd: RawCmd) -> Result<Receipt, CommandError> {
        self.local_mut()
            .ok_or_else(|| CommandError::Rejected("远程局不执行本地命令".into()))?
            .submit(cmd)
    }
    pub fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        self.local_mut()
            .map_or_else(Vec::new, |local| local.save(store))
    }
    #[cfg(feature = "factory")]
    pub fn snapshot(&self) -> crate::production_api::ProductionSnapshot {
        self.state().snapshot(self.now_ms())
    }
}
