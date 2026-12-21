//! 一座成形解析炉的运转：口机器的弱句柄，每次电网求解前收产物与高温工质、备料开工。

use crate::resolver_parts::{ResolverIds, Role};
use mw_endgame::resolver::{Blocked, Intake, Resolver, Rings, SampleKind, Yield};
use mw_endgame::resolver::{RETURN_FLUID_ML, WORKING_FLUID_ML};
use mw_endgame_grid::ResolverUnit;
use mw_machine::{Factory, Machine};
use mw_power::Port;
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{RwLock, Weak};

/// 一个口：机器口持弱句柄，能量口记电网下标。
pub(crate) struct PortCell {
    pub role: Role,
    pub pos: BlockPos,
    pub machine: Option<Weak<RwLock<Machine>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
}

impl PortCell {
    pub fn new(role: Role, pos: BlockPos) -> Self {
        Self {
            role,
            pos,
            machine: None,
            index: None,
            port: None,
        }
    }
}

/// 一座成形解析炉。
pub(crate) struct Row {
    pub unit: ResolverUnit,
    pub level: u8,
    pub ports: Vec<PortCell>,
    /// 已做出、产物出口还放不下的产物。
    pub owed: BTreeMap<u32, u64>,
    /// 上次求解时没开工的原因。
    pub blocked: Option<Blocked>,
}

fn kind(ids: &ResolverIds) -> SampleKind {
    // 样本等级由本模块按放进来的样本判断，规则库里固定记 1。
    SampleKind {
        item: 0,
        level: 1,
        yields: ids
            .yields
            .iter()
            .map(|&(item, full)| Yield { item, full })
            .collect(),
    }
}

/// 一台新单元。
pub(crate) fn new_unit(level: u8, rings: Rings, ids: &ResolverIds) -> ResolverUnit {
    let port = Port {
        node: 0,
        tier: level,
        width: 1,
        seq: 0,
    };
    ResolverUnit::new(
        port,
        Resolver::new(rings, level, kind(ids)),
        RETURN_FLUID_ML,
    )
}

impl Row {
    fn with(&self, role: Role, mut f: impl FnMut(&mut Machine)) -> bool {
        let found = self.ports.iter().find(|p| p.role == role);
        match found.and_then(|p| p.machine.as_ref()?.upgrade()) {
            Some(m) => {
                f(&mut m.write().unwrap_or_else(|e| e.into_inner()));
                true
            }
            None => false,
        }
    }

    /// 机器口晚于结构出现时按位置补接句柄。
    pub fn relink(&mut self, factory: &Factory) {
        for p in &mut self.ports {
            if matches!(p.role, Role::Power(_))
                || p.machine.as_ref().is_some_and(|w| w.strong_count() > 0)
            {
                continue;
            }
            p.machine = factory
                .machines
                .machine_at(p.pos)
                .and_then(|id| factory.plant.machine_handle(id));
        }
    }

    /// 本刻是否有在制批次且要电。
    pub fn running(&self, now: u64) -> bool {
        !mw_power::PowerClient::requests(&self.unit, now).is_empty()
    }

    /// 把单元走到 `now`，搬出产物与高温工质，空闲且备齐时开下一批。
    pub fn service(&mut self, now: u64, ids: &ResolverIds) {
        mw_power::PowerClient::step(&mut self.unit, now, &[]);
        for (item, n) in self.unit.take_products() {
            *self.owed.entry(item).or_default() += n;
        }
        self.unload();
        self.drain_hot(ids);
        self.blocked = None;
        if !self.running(now) {
            self.blocked = self.feed(ids);
        }
    }

    fn unload(&mut self) {
        let mut owed = std::mem::take(&mut self.owed);
        self.with(Role::Output, |m| {
            owed.retain(|&item, n| {
                let put = m.output.insert(item, u32::try_from(*n).unwrap_or(u32::MAX));
                *n -= u64::from(put);
                *n > 0
            });
        });
        self.owed = owed;
    }

    fn drain_hot(&mut self, ids: &ResolverIds) {
        let (Some(hot), mut left) = (ids.hot, self.unit.hot_fluid_ml()) else {
            return;
        };
        let mut moved = 0;
        self.with(Role::MediumOut, |m| {
            for t in &m.tanks_out {
                let mut t = t.write().unwrap_or_else(|e| e.into_inner());
                if left > 0 && t.contents().is_none_or(|(f, _)| f == hot) {
                    let room = u64::from(t.space()).min(left) as u32;
                    let got = u64::from(t.fill(hot, room).unwrap_or(0));
                    left -= got;
                    moved += got;
                }
            }
        });
        self.unit.take_hot_fluid(moved);
    }

    /// 备料开工；开不了时返回缺口，一样料都不扣。
    fn feed(&mut self, ids: &ResolverIds) -> Option<Blocked> {
        let (Some(gas), Some(hot)) = (ids.gas, ids.hot) else {
            return None;
        };
        // 上一批的产物或高温工质还没出清，先不开新批。
        if !self.owed.is_empty() || self.unit.hot_fluid_ml() > 0 {
            return Some(Blocked::OutputSpace { missing_ml: 0 });
        }
        let (mut ready, mut higher) = (0u32, None::<u8>);
        self.with(Role::Sample, |m| {
            for (item, n) in m.input.items() {
                match ids.samples.get(&item) {
                    Some(&level) if level <= self.level => ready += n,
                    Some(&level) => higher = Some(higher.map_or(level, |h| h.min(level))),
                    None => {}
                }
            }
        });
        let mut working = 0u64;
        self.with(Role::MediumIn, |m| {
            for t in &m.tanks_in {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                if let Some((_, n)) = t.contents().filter(|&(f, _)| f == gas) {
                    working += u64::from(n);
                }
            }
        });
        let mut space = 0u64;
        self.with(Role::MediumOut, |m| {
            for t in &m.tanks_out {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                if t.contents().is_none_or(|(f, _)| f == hot) {
                    space += u64::from(t.space());
                }
            }
        });
        let rings = self.unit.rings();
        if let (0, Some(need)) = (ready, higher) {
            return Some(Blocked::LevelTooLow {
                need,
                have: self.level,
            });
        }
        let intake = Intake {
            samples: ready,
            working_ml: working,
            out_space_ml: space,
        };
        let draw = match Resolver::new(rings, self.level, kind(ids)).check(&intake) {
            Ok(d) => d,
            Err(b) => return Some(b),
        };
        let level = self.level;
        self.with(Role::Sample, |m| {
            let mut left = draw.samples;
            let mut have: Vec<(u8, u32)> = m
                .input
                .items()
                .into_iter()
                .filter_map(|(item, _)| Some((*ids.samples.get(&item)?, item)))
                .filter(|&(l, _)| l <= level)
                .collect();
            have.sort_unstable();
            for (_, item) in have {
                left -= m.input.extract(item, left);
            }
        });
        self.with(Role::MediumIn, |m| {
            let mut left = WORKING_FLUID_ML as u32;
            for t in &m.tanks_in {
                let mut t = t.write().unwrap_or_else(|e| e.into_inner());
                if left > 0 && t.contents().is_some_and(|(f, _)| f == gas) {
                    left -= t.drain(left).map_or(0, |(_, n)| n);
                }
            }
        });
        self.unit.add_working_fluid(draw.working_ml);
        self.unit.add_samples(draw.samples);
        None
    }
}
