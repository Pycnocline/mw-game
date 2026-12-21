//! 泵件：贴在机器或储罐一个面上，和相邻的机器或储罐之间按 250 毫秒一拍搬液体。
//!
//! 机器取第一个输出罐当来源、第一个输入罐当目标，和流体管一致。搬运规则在
//! `mw_logistics::logistics_machine_covers::PumpCover`，放不下的液体不会被抽走。

use super::{Covers, STEP};
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{Direction, PumpCover, TICK_MS};
use mw_logistics::store::Tank;
use mw_machine::Factory;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockPos, World};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) struct FluidRun {
    key: (BlockPos, u8),
    pull: bool,
    cover: PumpCover,
    host: Shared<Tank>,
    other: Shared<Tank>,
}

#[derive(Default)]
pub(super) struct FluidSet(Vec<FluidRun>);

pub(super) struct SharedFluids(pub(super) Shared<FluidSet>);

impl PowerClient for SharedFluids {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.0.iter().map(|r| r.cover.next_ms()).min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        for run in &mut set.0 {
            let mut host = run.host.write().unwrap_or_else(|e| e.into_inner());
            let mut other = run.other.write().unwrap_or_else(|e| e.into_inner());
            run.cover.run(now_ms, &mut host, &mut other);
        }
    }
}

pub(super) fn new_set() -> Shared<FluidSet> {
    Arc::default()
}

/// 一格的储罐句柄：机器按取货方向给输出罐或输入罐，储罐方块取自己的罐。
fn open(
    factory: &Factory,
    tanks: &mut super::super::tanks::Tanks,
    world: &World,
    pos: BlockPos,
    source: bool,
) -> Option<Shared<Tank>> {
    if let Some(id) = factory.machines.machine_at(pos) {
        return factory.machine_tank(id, source, 0);
    }
    tanks.tank_at(world, pos)
}

impl Covers {
    /// 重建泵件的运行集，沿用没变的件的拍点。需要 [`Covers::rebuild`] 先清过宿主已不在的件。
    pub fn rebuild_fluids(
        &mut self,
        world: &World,
        factory: &Factory,
        tanks: &mut super::super::tanks::Tanks,
    ) {
        if !std::mem::take(&mut self.fluid_dirty) {
            return;
        }
        let touched = std::mem::take(&mut self.touched);
        let gone: Vec<(BlockPos, u8)> = self
            .cfg
            .iter()
            .filter(|(_, c)| c.pump)
            .map(|(k, _)| *k)
            .filter(|(p, _)| {
                touched.contains(p)
                    && factory.machines.machine_at(*p).is_none()
                    && tanks.tank_at(world, *p).is_none()
            })
            .collect();
        for key in gone {
            self.cfg.remove(&key);
        }
        let now = factory.plant.now_ms();
        let mut set = self.fluids.write().unwrap_or_else(|e| e.into_inner());
        let old: BTreeMap<(BlockPos, u8), (bool, u8, u64)> = set
            .0
            .drain(..)
            .map(|r| (r.key, (r.pull, r.cover.tier, r.cover.next_ms())))
            .collect();
        for (&(pos, face), cfg) in self.cfg.iter().filter(|(_, c)| c.pump) {
            let other = pos.offset(STEP[usize::from(face)]);
            let Some(host) = open(factory, tanks, world, pos, !cfg.pull) else {
                continue;
            };
            let Some(far) = open(factory, tanks, world, other, cfg.pull) else {
                continue;
            };
            let dir = if cfg.pull {
                Direction::Pull
            } else {
                Direction::Push
            };
            let next = match old.get(&(pos, face)) {
                Some(&(pull, tier, next)) if pull == cfg.pull && tier == cfg.tier => next,
                _ => (now / TICK_MS + 1) * TICK_MS,
            };
            set.0.push(FluidRun {
                key: (pos, face),
                pull: cfg.pull,
                cover: PumpCover::new(cfg.tier, dir).resume_at(next),
                host,
                other: far,
            });
        }
    }
}
