//! 泵件：贴在机器或储罐一个面上，和相邻的机器或储罐之间按 250 毫秒一拍搬液体。
//!
//! 机器取第一个输出罐当来源、第一个输入罐当目标，和流体管一致。搬运规则在
//! `mw_logistics::logistics_machine_covers::PumpCover`，放不下的液体不会被抽走。

use super::cfg::STEP;
use super::signal::SignalSet;
use super::{CoverCfg, Covers};
use crate::site::tanks::Tanks;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{Direction, PumpCover, TICK_MS};
use mw_logistics::store::Tank;
use mw_machine::Factory;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockPos, World};
use std::collections::BTreeMap;

struct FluidRun {
    key: (BlockPos, u8),
    cfg: CoverCfg,
    cover: PumpCover,
    host: Shared<Tank>,
    other: Shared<Tank>,
}

#[derive(Default)]
pub(super) struct FluidSet(Vec<FluidRun>);

pub(super) struct SharedFluids(pub(super) Shared<FluidSet>, pub(super) Shared<SignalSet>);

impl PowerClient for SharedFluids {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.0.iter().map(|r| r.cover.next_ms()).min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let signals = self.1.read().unwrap_or_else(|e| e.into_inner());
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        for run in &mut set.0 {
            if signals.is_off(run.key.0) {
                if run.cover.next_ms() <= now_ms {
                    let next = (now_ms / TICK_MS + 1) * TICK_MS;
                    run.cover = run.cover.clone().resume_at(next);
                }
                continue;
            }
            let mut host = run.host.write().unwrap_or_else(|e| e.into_inner());
            let mut other = run.other.write().unwrap_or_else(|e| e.into_inner());
            run.cover.run(now_ms, &mut host, &mut other);
        }
    }
}

/// 一格的储罐句柄：机器按取货方向给输出罐或输入罐，储罐方块取自己的罐。
fn open(
    factory: &Factory,
    tanks: &mut Tanks,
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
    /// 重建泵件的运行集，设置没变的件沿用拍点。
    pub(super) fn rebuild_pumps(&mut self, world: &World, factory: &Factory, tanks: &mut Tanks) {
        let now = factory.plant.now_ms();
        let mut set = self.fluids.write().unwrap_or_else(|e| e.into_inner());
        let old: BTreeMap<(BlockPos, u8), (CoverCfg, u64)> = set
            .0
            .drain(..)
            .map(|r| (r.key, (r.cfg, r.cover.next_ms())))
            .collect();
        for (&(pos, face), cfg) in &self.cfg {
            let &CoverCfg::Pump { tier, pull } = cfg else {
                continue;
            };
            let other = pos.offset(STEP[usize::from(face)]);
            let Some(host) = open(factory, tanks, world, pos, !pull) else {
                continue;
            };
            let Some(far) = open(factory, tanks, world, other, pull) else {
                continue;
            };
            let dir = if pull {
                Direction::Pull
            } else {
                Direction::Push
            };
            let next = match old.get(&(pos, face)) {
                Some((was, next)) if was == cfg => *next,
                _ => (now / TICK_MS + 1) * TICK_MS,
            };
            set.0.push(FluidRun {
                key: (pos, face),
                cfg: cfg.clone(),
                cover: PumpCover::new(tier, dir).resume_at(next),
                host,
                other: far,
            });
        }
    }
}
