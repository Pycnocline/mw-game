//! 单机世界装配表：底座持有物品、箱子与掉落物，工厂、库网与自定义玩法包按需挂载。
use crate::base_state::BaseState;
use crate::dropped::Dropped;
use crate::pack::{GameplayPack, PackConfig};
use crate::saving::Saving;
use crate::survival::{Bindings, Survival};
use mw_player::{Hit, Player, UseAction};
use mw_runtime::local::{Hook, LocalState, LocalWorld};
use mw_runtime::{RawCmd, StateStore};
use mw_stream::ChunkStreamer;
use mw_world::{Registry, WorldEvent};
use std::collections::BTreeSet;

pub(crate) struct Frame<'a> {
    pub streamer: &'a mut ChunkStreamer,
    pub registry: &'a Registry,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub player: &'a Player,
    pub bindings: &'a Bindings,
    pub physics: &'a mut crate::physics_host::Physics,
    pub survival: Option<Survival<'a>>,
    pub events: &'a [WorldEvent],
    pub terrain_events: &'a [WorldEvent],
    pub dt: f32,
    pub eye: glam::Vec3,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub action: Option<UseAction>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub target: Option<Hit>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub pressed: bool,
    pub drops: Vec<Dropped>,
    #[cfg(feature = "factory")]
    pub vacuum_enabled: bool,
    #[cfg(feature = "factory")]
    pub vacuum_changed: bool,
    #[cfg(feature = "factory")]
    pub industry_pool: Option<&'a mw_runtime::SimPool>,
    pub times: &'a mut crate::step_times::StepTimes,
    /// 本步要执行的动作请求，到达序即队列序，由 `base:actions` 钩子消费。
    pub requests: Vec<crate::actions::Req>,
    /// 动作钩子的结果，与请求同序。
    pub results: Vec<crate::actions::ActionResult>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub notices: &'a mut Vec<String>,
}

pub(crate) struct PlayState {
    pub base: BaseState,
    /// 动作宿主：外部队列、操作序号与地形域计数。
    pub actions: crate::actions::ActionHost,
    #[cfg(feature = "factory")]
    pub factory: Option<crate::factory_state::FactoryState>,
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
    pub fn open(
        registry: &Registry,
        seed: i64,
        mut saving: Option<&mut Saving>,
        mut config: PackConfig,
    ) -> Result<LocalWorld<Self>, String> {
        let (items, recipes) = crate::registry_setup::build_catalog(
            config.enable_factory,
            config.enable_vault,
            &config.packs,
        )
        .map_err(|e| format!("物品表：{e:?}"))?;
        let base = BaseState::open(registry, items, recipes, saving.as_deref_mut())?;
        let saving = saving.as_deref();
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut now = 0u64;
        #[cfg(feature = "factory")]
        let factory = if config.enable_factory {
            let (f_items, f_recipes) = crate::registry_setup::build_catalog(
                config.enable_factory,
                config.enable_vault,
                &config.packs,
            )
            .map_err(|e| format!("工场物品表：{e:?}"))?;
            let (mut state, clock) = match saving {
                Some(s) => s.with_store(|store| {
                    crate::factory_state::FactoryState::open(
                        registry,
                        f_items,
                        &f_recipes,
                        seed,
                        Some(store),
                    )
                }),
                None => crate::factory_state::FactoryState::open(
                    registry, f_items, &f_recipes, seed, None,
                ),
            }?;
            state.tanks.ports = base.chests.locks.ports().clone();
            now = clock;
            let mut state = state;
            install_pack_sites(&mut state, registry)?;
            Some(state)
        } else {
            None
        };
        #[cfg(not(feature = "factory"))]
        let _ = seed;
        #[cfg(feature = "vault")]
        let vault = if config.enable_vault {
            Some(crate::vault::open(registry, saving, &base.items))
        } else {
            None
        };
        let mut unreadable = BTreeSet::new();
        if let Some(s) = saving {
            for pack in &mut config.packs {
                if let Err(e) = s.with_store(|store| pack.load(now, store)) {
                    eprintln!("玩法包 {} 读档失败：{e}", pack.id());
                    unreadable.insert(pack.id().to_string());
                }
            }
        }
        let mut simulation = LocalWorld::new(
            Self {
                base,
                actions: Default::default(),
                #[cfg(feature = "factory")]
                factory,
                #[cfg(feature = "vault")]
                vault,
                packs: config.packs,
                unreadable,
                #[cfg(feature = "factory")]
                models: crate::plates::Models::open(registry),
            },
            now,
        )?;
        #[cfg(feature = "factory")]
        if !config.enable_factory {
            for id in [
                mw_mod_machine::MACHINE_ID,
                mw_mod_power::BLOCK_POWER_ID,
                mw_mod_logistics::LOGISTICS_ID,
                mw_mod_structure::STRUCTURE_ID,
                mw_mod_fluidfield::FLUIDFIELD_ID,
            ] {
                let _ = simulation.disable(id);
            }
        }
        #[cfg(feature = "vault")]
        if !config.enable_vault {
            let _ = simulation.disable(mw_mod_vault::VAULT_ID);
        }
        if let Some(s) = saving {
            if let Err(e) = s.with_store(|store| simulation.restore_clock(store)) {
                eprintln!("存档里的运行时状态无法读取，已跳过并沿用默认状态：{e}");
            }
        }
        Ok(simulation)
    }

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
            self.apply_command(cmd, now)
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

#[cfg(feature = "factory")]
fn install_pack_sites(
    state: &mut crate::factory_state::FactoryState,
    registry: &mw_world::Registry,
) -> Result<(), String> {
    let packs = mw_packs::pack_sites(); // 与服务端同一份汇总
    let bindings: Vec<mw_factory_host::SiteBinding> = packs
        .sites
        .iter()
        .map(|s| mw_factory_host::SiteBinding {
            block: s.block,
            target: s.target,
            place_args: s.place_args,
        })
        .collect();
    state.install_sites(&packs.modules, &bindings, registry)?;
    if let Some(sites) = &mut state.sites {
        sites.watch_crafts::<mw_packs::EssenceNetView>(mw_packs::ESSENCE_NET_ID);
        crate::expedition::watch(sites);
    }
    #[cfg(feature = "farm")]
    if let Some(sites) = &mut state.sites {
        sites.watch_world::<mw_packs::FarmDeviceView>(
            mw_packs::FARM_DEVICES_ID,
            &mw_packs::DEVICE_PROBES,
            registry,
        );
        sites.watch_stock::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
        sites.watch_stock::<mw_packs::FarmManagerView>(mw_packs::FARM_MANAGER_ID);
        sites.watch_stock::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
        sites.watch_rain::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
        sites.watch_world::<mw_packs::FarmManagerView>(
            mw_packs::FARM_MANAGER_ID,
            &[mw_packs::FRAME_BLOCK],
            registry,
        );
    }
    Ok(())
}
