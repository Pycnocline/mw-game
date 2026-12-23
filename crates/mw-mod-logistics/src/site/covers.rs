//! 机器面件：贴在机器、箱子或储罐一个面上的件。
//!
//! 搬运与强度规则在 `mw_logistics`，本模块只做接线：记着哪一格的哪个面贴了什么、世界变了就
//! 重新找两端、把运行集挂到工厂时钟上。物品与液体只在两个存储之间一手交一手，接收方放不下的
//! 退回来源，没有在途状态，所以重建不会丢货。
//!
//! 分工：`items` 推送与定量，`link` 与信号电路交换，`pump` 泵，`signal` 信号与开关，`save` 存档，`cfg` 设置类型。

use super::containers::ChestAccess;
use super::tanks::Tanks;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{MAX_COVER_TIER, SIGNAL_MAX};
use mw_machine::Factory;
use mw_world::{BlockPos, Coord, PosMap, World};
use std::collections::BTreeMap;
use std::sync::Arc;

mod cfg;
mod dirty;
mod items;
mod link;
mod meter;
mod pump;
mod save;
mod signal;

use cfg::STEP;
pub use cfg::{CoverCfg, CoverError, SignalSource, FACES, WHITELIST_MAX};
pub use link::{CoverLinks, FaceKey};
pub use meter::METER_INTERVAL_MS;
pub use mw_logistics::logistics_machine_covers::MeterMode;

/// 世界里所有贴着的机器面件。
pub struct Covers {
    cfg: BTreeMap<(BlockPos, u8), CoverCfg>,
    /// 贴着件的格与用掉的面（按位）。世界事件很多时查它，不查有序表。
    faces: PosMap<u8>,
    runs: Shared<items::RunSet>,
    fluids: Shared<pump::FluidSet>,
    signals: Shared<signal::SignalSet>,
    /// 上一次取走的强度变化。
    changes: Vec<([Coord; 3], u8, u8)>,
    /// 还没重建的部分。
    pending: dirty::Pending,
    item_count: u32,
}

impl Covers {
    /// 把运行集挂到工厂时钟上。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let runs: Shared<items::RunSet> = Arc::default();
        let fluids: Shared<pump::FluidSet> = Arc::default();
        let signals: Shared<signal::SignalSet> = Arc::default();
        let plant = &mut factory.plant;
        plant.add_client(Box::new(signal::SharedSignals(signals.clone())));
        plant.add_client(Box::new(items::SharedRuns(runs.clone(), signals.clone())));
        plant.add_client(Box::new(pump::SharedFluids(
            fluids.clone(),
            signals.clone(),
        )));
        Self {
            cfg: BTreeMap::new(),
            faces: PosMap::default(),
            runs,
            fluids,
            signals,
            changes: Vec::new(),
            pending: Default::default(),
            item_count: item_count as u32,
        }
    }

    /// 校验一个设置，不改任何状态。
    pub fn check(face: u8, cfg: &CoverCfg) -> Result<(), CoverError> {
        if face >= FACES {
            return Err(CoverError::BadFace);
        }
        match cfg {
            CoverCfg::Push { tier, .. } | CoverCfg::Pump { tier, .. } if *tier > MAX_COVER_TIER => {
                Err(CoverError::BadTier)
            }
            CoverCfg::Push {
                keys, rule: None, ..
            } if keys.len() > WHITELIST_MAX => Err(CoverError::TooMany),
            CoverCfg::Meter { mode, .. } if !mode.valid() => Err(CoverError::BadMeter),
            CoverCfg::Switch(threshold) if *threshold > SIGNAL_MAX => Err(CoverError::BadThreshold),
            _ => Ok(()),
        }
    }

    /// 在 `pos` 的 `face` 面贴上（或换掉）一个件。
    pub fn set(&mut self, pos: BlockPos, face: u8, cfg: CoverCfg) -> Result<(), CoverError> {
        Self::check(face, &cfg)?;
        let switch = matches!(cfg, CoverCfg::Switch(_));
        if self.cfg.insert((pos, face), cfg.clone()) != Some(cfg) {
            if !switch {
                self.signals_mut().unhear((pos, face));
            }
            self.signals_mut().forget((pos, face));
            self.note_link(pos);
        }
        *self.faces.entry(pos).or_default() |= 1 << face;
        self.pending.key((pos, face));
        Ok(())
    }

    /// 设了规则的推送件与规则原文，读档后宿主据此重新判定。
    pub fn rules(&self) -> Vec<(BlockPos, u8, String)> {
        self.cfg
            .iter()
            .filter_map(|(&(p, face), c)| match c {
                CoverCfg::Push { rule, .. } => Some((p, face, rule.clone()?)),
                _ => None,
            })
            .collect()
    }

    /// 这一格有没有贴读数件。
    pub fn shows_readout(&self, pos: BlockPos) -> bool {
        self.at(pos).any(|(_, c)| *c == CoverCfg::Readout)
    }

    /// 取下一个面上的件，返回它原来的设置。
    pub fn remove(&mut self, pos: BlockPos, face: u8) -> Option<CoverCfg> {
        let old = self.cfg.remove(&(pos, face));
        if old.is_some() {
            self.drop_face(pos, face);
            self.signals_mut().forget((pos, face));
            self.signals_mut().unhear((pos, face));
            self.note_link(pos);
            self.pending.key((pos, face));
        }
        old
    }

    fn drop_face(&mut self, pos: BlockPos, face: u8) {
        if let Some(mask) = self.faces.get_mut(&pos) {
            *mask &= !(1 << face);
            if *mask == 0 {
                self.faces.remove(&pos);
            }
        }
    }

    /// 一个面上的件的设置。
    pub fn get(&self, pos: BlockPos, face: u8) -> Option<&CoverCfg> {
        self.cfg.get(&(pos, face))
    }

    /// 一格上贴着的全部件，按面序号排。
    pub fn at(&self, pos: BlockPos) -> impl Iterator<Item = (u8, &CoverCfg)> {
        self.cfg
            .range((pos, 0)..=(pos, FACES))
            .map(|((_, f), c)| (*f, c))
    }

    /// 这一格上有没有面件。
    pub fn has(&self, pos: BlockPos) -> bool {
        self.faces.contains_key(&pos)
    }

    /// 这一格上信号件给出的强度，多个取最大，没有信号件是 0。强度按 250 毫秒一拍取样。
    pub fn signal(&self, pos: BlockPos) -> u8 {
        self.signals
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .strength(pos)
    }

    /// 六个邻格里信号件给出的最大强度，给挨着被监视设备的报警器、阀门之类用。
    pub fn signal_around(&self, pos: BlockPos) -> u8 {
        let signals = self.signals.read().unwrap_or_else(|e| e.into_inner());
        STEP.iter()
            .map(|s| signals.strength(pos.offset(*s)))
            .max()
            .unwrap_or(0)
    }

    /// 这一格是不是被开关件停住了。
    pub fn is_switched_off(&self, pos: BlockPos) -> bool {
        self.signals
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .is_off(pos)
    }

    /// 取走上次调用以来强度变过的格子：坐标、旧强度、新强度，按坐标升序。
    ///
    /// 取走即清，只应有一个取走方（宿主），其他使用者从它那里分发。
    pub fn take_signal_changes(&mut self) -> &[([Coord; 3], u8, u8)] {
        let mut changes = std::mem::take(&mut self.changes);
        self.signals_mut().take_changes(&mut changes);
        self.changes = changes;
        &self.changes
    }

    fn signals_mut(&self) -> std::sync::RwLockWriteGuard<'_, signal::SignalSet> {
        self.signals.write().unwrap_or_else(|e| e.into_inner())
    }

    /// 重建的第一步：推送件与定量件。后面必须接着调 [`Covers::rebuild_tanks`]。
    /// 分两步是因为单机的箱子和储罐表在同一个宿主对象里，不能同时可变借用。
    pub fn rebuild<C: ChestAccess>(&mut self, world: &World, factory: &Factory, chests: &mut C) {
        if !self.pending.dirty {
            return;
        }
        self.resolve_pending(world, chests);
        // 只留下已经不是机器也不是箱子的宿主，下一步再排除储罐。
        self.pending.hosts.retain(|p| {
            factory.machines.machine_at(*p).is_none() && !chests.is_chest_block(world, *p)
        });
        self.rebuild_items(world, factory, chests);
        self.rebuild_signal_stores(world, factory, chests);
    }

    /// 重建的第二步：泵件、储罐上的信号件，然后让开关件生效。宿主已经不在的面件在这里取消。
    pub fn rebuild_tanks(&mut self, world: &World, factory: &Factory, tanks: &mut Tanks) {
        if !self.pending.dirty {
            return;
        }
        let gone: Vec<(BlockPos, u8)> = std::mem::take(&mut self.pending.hosts)
            .into_iter()
            .filter(|&p| tanks.tank_at(world, p).is_none())
            .flat_map(|p| self.at(p).map(move |(face, _)| (p, face)))
            .collect();
        for (pos, face) in gone {
            self.remove(pos, face);
        }
        self.rebuild_pumps(world, factory, tanks);
        self.finish_signals(world, factory, tanks);
        // `remove` 记下的件本次已经处理过。
        self.pending.clear();
    }
}
