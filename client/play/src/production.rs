//! 桌面工场装配表。运行时持有唯一现场，地形、玩家和背包只在一帧内借入。
use crate::conduits::Conduits;
use crate::containers::Containers;
use crate::industry::Industry;
use crate::loose::Loose;
use crate::saving::Saving;
use crate::survival::{Bindings, Mode, Survival};
use crate::vault::VaultNet;
use mw_machine::Dropped;
use mw_mod_drops::DROPS_ID;
use mw_mod_fluidfield::FLUIDFIELD_ID;
use mw_mod_logistics::LOGISTICS_ID;
use mw_mod_machine::{ThermalSite, MACHINE_ID};
use mw_mod_power::BLOCK_POWER_ID;
use mw_mod_structure::{StructureSite, MINI_KILN, STRUCTURE_ID};
use mw_mod_vault::VAULT_ID;
use mw_player::{Hit, Player, UseAction};
use mw_runtime::local::{Hook, LocalState, LocalWorld};
use mw_runtime::{RawCmd, Stage, StateStore};
use mw_stream::ChunkStreamer;
use mw_world::{Registry, WorldEvent};

const THERMAL: &str = "workshop_thermal";

pub(crate) struct Frame<'a> {
    pub streamer: &'a mut ChunkStreamer,
    pub registry: &'a Registry,
    pub player: &'a Player,
    pub bindings: &'a Bindings,
    pub falling: &'a mut crate::falling::Falling,
    pub fluids: &'a mut crate::fluids::Fluids,
    pub survival: Option<Survival<'a>>,
    pub events: &'a [WorldEvent],
    pub terrain_events: &'a [WorldEvent],
    pub dt: f32,
    pub eye: glam::Vec3,
    pub action: Option<UseAction>,
    pub target: Option<Hit>,
    pub pressed: bool,
    pub drops: Vec<Dropped>,
    pub times: &'a mut crate::step_times::StepTimes,
    pub notices: &'a mut Vec<String>,
}

pub(crate) struct Production {
    pub industry: Industry,
    pub vault: VaultNet,
    pub conduits: Conduits,
    pub containers: Containers,
    pub loose: Loose,
    pub structures: StructureSite,
    pub thermal: ThermalSite,
}

impl Production {
    pub fn open(
        registry: &Registry,
        seed: i64,
        saving: Option<&Saving>,
    ) -> Result<LocalWorld<Self>, String> {
        let mut industry = Industry::new(registry)?.with_wells(seed);
        if let Some(s) = saving {
            for problem in s.with_store(|store| industry.load_state(store)) {
                eprintln!("存档里的工业状态读不出：{problem}");
            }
        }
        let (vault, conduits, containers) = crate::state::load(registry, &industry, saving);
        // 旧版只有井口域记录世界时钟，机器和电力库存仍等区块流入，不能重算历史。
        let now = industry.wells.as_ref().map_or(0, |w| w.now_ms());
        industry.shop.factory.plant.advance_to(now)?;
        let mut simulation = LocalWorld::new(
            Self {
                thermal: ThermalSite::install(&mut industry.shop.factory, registry),
                industry,
                vault,
                conduits,
                containers,
                loose: Loose::open(saving),
                structures: StructureSite::new(registry, &[MINI_KILN])?,
            },
            now,
        )?;
        if let Some(s) = saving {
            s.with_store(|store| simulation.restore_clock(store))?;
        }
        Ok(simulation)
    }
}

impl LocalState for Production {
    type Frame<'a> = Frame<'a>;
    type View = crate::production_api::ProductionSnapshot;

    fn hooks() -> Vec<Hook<Self>> {
        use Stage::*;
        vec![
            Hook(VAULT_ID, Commands, |p, f, _| {
                p.vault.apply(f.streamer.world(), f.events);
                f.times.lap("events.vault");
                !f.events.is_empty()
            }),
            Hook(LOGISTICS_ID, Commands, |p, f, _| {
                let world = f.streamer.world();
                p.conduits.on_events(world, f.events);
                f.times.lap("conduits");
                f.drops.extend(p.containers.on_events(world, f.events));
                f.times.lap("events.containers");
                !f.events.is_empty()
            }),
            Hook(BLOCK_POWER_ID, Commands, |p, f, _| {
                // 先接入同一工厂的电源、储能、线缆和机器，再解析运输端点。
                f.drops
                    .extend(p.industry.apply(f.streamer.world(), f.events));
                f.times.lap("events.machines");
                !f.events.is_empty()
            }),
            Hook(STRUCTURE_ID, PreSim, |p, f, _| {
                p.structures.apply(f.streamer.world(), f.events)
            }),
            Hook(MACHINE_ID, PreSim, |p, f, _| {
                p.thermal.apply(
                    &mut p.industry.shop.factory,
                    f.streamer.world(),
                    f.events,
                    |pos| p.structures.formed(pos),
                );
                !f.events.is_empty()
            }),
            Hook(LOGISTICS_ID, PreSim, |p, f, _| {
                let back = p.industry.run_pipes(
                    f.streamer.world(),
                    &mut p.conduits,
                    &mut p.containers,
                    f.events,
                );
                let changed = !back.is_empty();
                f.drops.extend(back);
                f.times.lap("events");
                changed
            }),
            Hook("base:terrain", PreSim, |_, f, _| {
                let broken = f.fall(f.terrain_events, f.dt);
                f.drops.extend(broken);
                f.times.lap("fall");
                !f.events.is_empty()
            }),
            Hook(FLUIDFIELD_ID, PreSim, |p, _, t| {
                p.industry.wells.as_ref().is_some_and(|w| w.settle_to(t.to))
            }),
            Hook(MACHINE_ID, Sim, |p, f, t| {
                p.industry
                    .shop
                    .advance(f.streamer.world(), t.to - t.from)
                    .expect("时钟单调");
                p.thermal.step_racks(t.to);
                f.times.lap("industry");
                t.to != t.from || !f.events.is_empty()
            }),
            Hook(VAULT_ID, PostSim, |p, f, _| {
                let Some(mut s) = f.survival.take() else {
                    f.times.lap("disks");
                    return false;
                };
                let notice = f.disk_round(&mut p.vault, &mut s, f.action, f.target, f.pressed);
                let changed = notice.is_some();
                f.notices.extend(notice);
                f.survival = Some(s);
                f.times.lap("disks");
                changed
            }),
            Hook(DROPS_ID, PostSim, |p, f, _| {
                if let Some(s) = f.survival.as_ref() {
                    let drops = std::mem::take(&mut f.drops);
                    f.drops = if s.mode == Mode::Creative {
                        crate::creative::discard_items(drops)
                    } else {
                        p.loose.drop_from_machines(s.items, drops)
                    };
                }
                let active = p.loose.all().iter().next().is_some();
                p.loose.step(
                    f.streamer.world(),
                    f.registry,
                    f.dt,
                    f.eye,
                    f.survival.as_mut(),
                );
                f.times.lap("loose");
                active
            }),
        ]
    }

    fn writes(id: &str) -> &'static [&'static str] {
        if id == MACHINE_ID {
            &[BLOCK_POWER_ID, LOGISTICS_ID]
        } else {
            &[]
        }
    }

    fn align(&mut self, now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        self.industry
            .shop
            .factory
            .plant
            .advance_to(now_ms)
            .map_err(String::from)?;
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(now_ms);
        }
        self.industry.load_transit(store)?;
        if let Some(bytes) = store.read_state(THERMAL).map_err(|e| e.to_string())? {
            self.thermal.load(&bytes, now_ms)?;
        }
        Ok(())
    }

    fn command(&mut self, cmd: &RawCmd, now: u64) -> Result<Vec<u8>, String> {
        self.apply_command(cmd, now)
    }

    fn view(&self, now: u64) -> Self::View {
        self.snapshot(now)
    }

    fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.industry.save_state(store);
        if let Err(e) = self.industry.save_transit(store) {
            failed.push(e);
        }
        if let Err(e) = store.write_state(THERMAL, &self.thermal.save(self.industry.now_ms())) {
            failed.push(format!("{THERMAL}：{e}"));
        }
        failed.extend(self.conduits.save_state(store));
        failed.extend(self.containers.save_state(store));
        failed.extend(self.loose.save_state(store));
        failed.extend(self.vault.save_state(store, self.industry.items()));
        failed
    }
}
