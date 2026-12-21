//! 信号件与开关件（同格直连）。
//!
//! 信号件每 250 毫秒读一次宿主，给出 0 至 15 的强度；同一格的开关件在强度低于阈值时停住宿主
//! 机器和同格的推送、定量、泵件，库存与批次进度原样保留。取样放在 `refuel`：它在排电之前
//! 运行，当拍的开关结果当拍生效。强度随存档保存，读档后不必等下一拍。

use super::cfg::SignalSource;
use super::{CoverCfg, Covers};
use crate::site::containers::ChestAccess;
use crate::site::tanks::Tanks;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{SignalReading, TICK_MS};
use mw_logistics::store::{ItemStore, Tank};
use mw_machine::{Factory, MachineProbe};
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::{BlockPos, World};
use std::collections::{BTreeMap, BTreeSet};

enum Source {
    Store(Shared<dyn ItemStore>),
    Tank(Shared<Tank>),
    Machine(MachineProbe, SignalSource),
}

impl Source {
    fn read(&self) -> u8 {
        let scaled = |(value, max)| SignalReading::Scaled { value, max };
        match self {
            Source::Store(s) => {
                let level = s.read().unwrap_or_else(|e| e.into_inner()).fill_level();
                level.map_or(0, |l| scaled(l).strength())
            }
            Source::Tank(t) => {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                scaled((t.amount(), t.capacity())).strength()
            }
            Source::Machine(m, SignalSource::Stock) => scaled(m.stock()).strength(),
            Source::Machine(m, SignalSource::Progress) => scaled(m.progress()).strength(),
            Source::Machine(m, SignalSource::Working) => {
                SignalReading::Flag(m.working()).strength()
            }
        }
    }
}

struct Sensor {
    key: (BlockPos, u8),
    source: Source,
}

#[derive(Default)]
pub(super) struct SignalSet {
    sensors: Vec<Sensor>,
    /// 最近一次取样的强度，也是存档内容。
    pub(super) levels: BTreeMap<(BlockPos, u8), u8>,
    /// 有开关件的格与它要求的强度（多个开关取最高）。
    switches: BTreeMap<BlockPos, u8>,
    machines: BTreeMap<BlockPos, MachineProbe>,
    off: BTreeSet<BlockPos>,
    next_ms: u64,
}

impl SignalSet {
    pub(super) fn strength(&self, pos: BlockPos) -> u8 {
        self.levels
            .range((pos, 0)..=(pos, u8::MAX))
            .map(|(_, &v)| v)
            .max()
            .unwrap_or(0)
    }

    pub(super) fn is_off(&self, pos: BlockPos) -> bool {
        self.off.contains(&pos)
    }

    pub(super) fn forget(&mut self, key: (BlockPos, u8)) {
        self.levels.remove(&key);
    }

    fn sample(&mut self) {
        for s in &self.sensors {
            self.levels.insert(s.key, s.source.read());
        }
    }

    fn apply_switches(&mut self) {
        let off: BTreeSet<BlockPos> = self
            .switches
            .iter()
            .filter(|(&pos, &need)| self.strength(pos) < need)
            .map(|(&pos, _)| pos)
            .collect();
        for (pos, probe) in &self.machines {
            probe.set_paused(off.contains(pos));
        }
        self.off = off;
    }
}

pub(super) struct SharedSignals(pub(super) Shared<SignalSet>);

impl PowerClient for SharedSignals {
    fn refuel(&mut self, _grid: &mut Grid, now_ms: u64) {
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        if set.sensors.is_empty() || now_ms < set.next_ms {
            return;
        }
        set.next_ms = (now_ms / TICK_MS + 1) * TICK_MS;
        set.sample();
        set.apply_switches();
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        (!set.sensors.is_empty()).then_some(set.next_ms)
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Power]) {}
}

impl Covers {
    /// 机器与箱子上的信号件，以及开关件要停的机器。
    pub(super) fn rebuild_signal_stores<C: ChestAccess>(
        &mut self,
        world: &World,
        factory: &Factory,
        chests: &mut C,
    ) {
        let mut set = self.signals.write().unwrap_or_else(|e| e.into_inner());
        // 先全部放开，撤掉的开关件不会把机器永远停住。
        for probe in set.machines.values() {
            probe.set_paused(false);
        }
        set.machines.clear();
        set.switches.clear();
        set.sensors.clear();
        set.off.clear();
        for (&(pos, face), cfg) in &self.cfg {
            let machine = factory.machines.machine_at(pos);
            match *cfg {
                CoverCfg::Signal(what) => {
                    let source = match machine {
                        Some(id) => factory.machine_probe(id).map(|p| Source::Machine(p, what)),
                        None if what == SignalSource::Stock => chests
                            .chest_endpoint(world, pos)
                            .map(|(_, s)| Source::Store(s)),
                        None => None,
                    };
                    if let Some(source) = source {
                        set.sensors.push(Sensor {
                            key: (pos, face),
                            source,
                        });
                    }
                }
                CoverCfg::Switch(need) => {
                    let top = set.switches.entry(pos).or_insert(0);
                    *top = (*top).max(need);
                    if let Some(probe) = machine.and_then(|id| factory.machine_probe(id)) {
                        set.machines.insert(pos, probe);
                    }
                }
                _ => {}
            }
        }
    }

    /// 补上储罐上的信号件，新件立即取样一次，然后让开关件生效。
    pub(super) fn finish_signals(&mut self, world: &World, factory: &Factory, tanks: &mut Tanks) {
        let now = factory.plant.now_ms();
        let mut set = self.signals.write().unwrap_or_else(|e| e.into_inner());
        for (&(pos, face), cfg) in &self.cfg {
            let stock = matches!(cfg, CoverCfg::Signal(SignalSource::Stock));
            if stock && factory.machines.machine_at(pos).is_none() {
                if let Some(t) = tanks.tank_at(world, pos) {
                    set.sensors.push(Sensor {
                        key: (pos, face),
                        source: Source::Tank(t),
                    });
                }
            }
        }
        let fresh: Vec<((BlockPos, u8), u8)> = set
            .sensors
            .iter()
            .filter(|s| !set.levels.contains_key(&s.key))
            .map(|s| (s.key, s.source.read()))
            .collect();
        set.levels.extend(fresh);
        set.next_ms = (now / TICK_MS + 1) * TICK_MS;
        set.apply_switches();
    }
}
