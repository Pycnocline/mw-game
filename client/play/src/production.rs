//! 单机世界装配表：底座持有物品、箱子与掉落物，工厂、库网与自定义玩法包按需挂载。
mod frame;
mod open;

pub(crate) use frame::Frame;

use crate::base_state::BaseState;
use crate::pack::GameplayPack;
use mw_runtime::local::{Hook, LocalState};
use mw_runtime::{RawCmd, StateStore};
use std::collections::BTreeSet;

pub(crate) struct PlayState {
    pub base: BaseState,
    /// 动作宿主：外部队列、操作序号与地形域计数。
    pub actions: crate::actions::ActionHost,
    #[cfg(feature = "factory")]
    pub factory: Option<crate::factory_state::FactoryState>,
    /// 工厂按固定节拍推进，这里记着它落后世界多久。
    #[cfg(feature = "factory")]
    pub beat: crate::production_hooks::beat::Beat,
    /// 存档时提前结算、下一帧要接上的部分。
    pub settled: crate::save_settle::Settled,
    #[cfg(feature = "vault")]
    pub vault: Option<crate::vault::VaultNet>,
    pub packs: Vec<Box<dyn GameplayPack>>,
    /// 读档失败的玩法包：内存里是空状态，存档时跳过它，盘上原数据保留。
    pub(crate) unreadable: BTreeSet<String>,
    /// 成形结构的整体模型登记表；注册表没有整板外观时为空。
    #[cfg(feature = "factory")]
    pub models: Option<crate::plates::Models>,
}

impl PlayState {
    pub fn unload_pack(&mut self, id: &str) -> bool {
        let before = self.packs.len();
        self.packs.retain(|p| p.id() != id);
        self.packs.len() != before
    }
}

impl LocalState for PlayState {
    type Frame<'a> = Frame<'a>;
    #[cfg(feature = "factory")]
    type View = crate::production_api::ProductionSnapshot;
    #[cfg(not(feature = "factory"))]
    type View = crate::base_state::BaseSnapshot;

    fn hooks() -> Vec<Hook<Self>> {
        crate::production_hooks::build_hooks()
    }

    fn writes(id: &str) -> &'static [&'static str] {
        #[cfg(feature = "factory")]
        if id == mw_mod_machine::MACHINE_ID {
            return &[mw_mod_power::BLOCK_POWER_ID, mw_mod_logistics::LOGISTICS_ID];
        }
        let _ = id;
        &[]
    }

    fn align(&mut self, now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        #[cfg(feature = "factory")]
        if let Some(factory) = self.factory.as_mut() {
            if let Err(e) = factory.align(now_ms, store) {
                eprintln!("存档里的工厂状态对齐失败，已跳过：{e}");
            }
        }
        for pack in &mut self.packs {
            match pack.load(now_ms, store) {
                Ok(()) => {
                    self.unreadable.remove(pack.id());
                }
                Err(e) => {
                    eprintln!("玩法包 {} 读档失败，保留原存档不覆盖：{e}", pack.id());
                    self.unreadable.insert(pack.id().to_string());
                }
            }
        }
        Ok(())
    }

    fn command(&mut self, cmd: &RawCmd, now: u64) -> Result<Vec<u8>, String> {
        #[cfg(feature = "factory")]
        {
            let _ = now;
            self.apply_command(cmd)
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = (cmd, now);
            Err("当前未启用工厂玩法包".into())
        }
    }

    fn view(&self, now: u64) -> Self::View {
        #[cfg(feature = "factory")]
        {
            self.snapshot(now)
        }
        #[cfg(not(feature = "factory"))]
        {
            self.base.snapshot(now)
        }
    }

    fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = Vec::new();
        #[cfg(feature = "factory")]
        if let Some(factory) = self.factory.as_mut() {
            failed.extend(factory.save_domains(store));
        }

        failed.extend(self.base.loose.save_state(store));
        #[cfg(feature = "vault")]
        if let Some(vault) = self.vault.as_mut() {
            failed.extend(vault.save_state(store, &self.base.items));
        }
        let unreadable = &self.unreadable;
        for pack in self
            .packs
            .iter_mut()
            .filter(|p| !unreadable.contains(p.id()))
        {
            failed.extend(pack.save(store));
        }
        failed
    }
}
