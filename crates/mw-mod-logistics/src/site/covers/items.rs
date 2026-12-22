//! 推送件与定量件的运行集。

use super::cfg::STEP;
use super::signal::SignalSet;
use super::{meter, CoverCfg, Covers, METER_INTERVAL_MS};
use crate::site::containers::ChestAccess;
use crate::site::endpoint::open_store as open;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{Direction, MeterMode, PushCover, TICK_MS};
use mw_logistics::store::ItemStore;
use mw_machine::Factory;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockPos, World};
use std::collections::BTreeMap;

enum Act {
    Push(PushCover),
    Meter {
        item: u32,
        mode: MeterMode,
        next_ms: u64,
    },
}

impl Act {
    fn next_ms(&self) -> u64 {
        match self {
            Act::Push(c) => c.next_ms(),
            Act::Meter { next_ms, .. } => *next_ms,
        }
    }
}

struct Run {
    key: (BlockPos, u8),
    cfg: CoverCfg,
    pull: bool,
    act: Act,
    host: Shared<dyn ItemStore>,
    other: Shared<dyn ItemStore>,
}

#[derive(Default)]
pub(super) struct RunSet(BTreeMap<(BlockPos, u8), Run>);

pub(super) struct SharedRuns(pub(super) Shared<RunSet>, pub(super) Shared<SignalSet>);

impl PowerClient for SharedRuns {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.0.values().map(|r| r.act.next_ms()).min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let signals = self.1.read().unwrap_or_else(|e| e.into_inner());
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        for run in set.0.values_mut() {
            // 被开关件停住时拍点照走但不搬，恢复后不补发。
            let off = signals.is_off(run.key.0);
            let mut host = run.host.write().unwrap_or_else(|e| e.into_inner());
            let mut other = run.other.write().unwrap_or_else(|e| e.into_inner());
            match &mut run.act {
                Act::Push(cover) if off => {
                    if cover.next_ms() <= now_ms {
                        let next = (now_ms / TICK_MS + 1) * TICK_MS;
                        *cover = cover.clone().resume_at(next);
                    }
                }
                Act::Push(cover) => {
                    cover.run(now_ms, &mut *host, &mut *other);
                }
                Act::Meter {
                    item,
                    mode,
                    next_ms,
                } => {
                    while *next_ms <= now_ms {
                        *next_ms += METER_INTERVAL_MS;
                        if off {
                            continue;
                        }
                        if run.pull {
                            meter::act(*mode, *item, &mut *other, &mut *host);
                        } else {
                            meter::act(*mode, *item, &mut *host, &mut *other);
                        }
                    }
                }
            }
        }
    }
}

impl Covers {
    /// 重接待重建的推送件与定量件，设置没变的件沿用原来的拍点。
    pub(super) fn rebuild_items<C: ChestAccess>(
        &mut self,
        world: &World,
        factory: &Factory,
        chests: &mut C,
    ) {
        let now = factory.plant.now_ms();
        let mut set = self.runs.write().unwrap_or_else(|e| e.into_inner());
        for &(pos, face) in &self.pending.keys {
            let old = set.0.remove(&(pos, face));
            let Some(cfg) = self.cfg.get(&(pos, face)) else {
                continue;
            };
            let (pull, step) = match cfg {
                CoverCfg::Push { pull, .. } => (*pull, TICK_MS),
                CoverCfg::Meter { pull, .. } => (*pull, METER_INTERVAL_MS),
                _ => continue,
            };
            let other = pos.offset(STEP[usize::from(face)]);
            let count = self.item_count;
            let Some(host) = open(factory, chests, world, pos, other, (!pull).then_some(count))
            else {
                continue;
            };
            let Some(far) = open(factory, chests, world, other, pos, pull.then_some(count)) else {
                continue;
            };
            let next = match &old {
                Some(was) if was.cfg == *cfg => was.act.next_ms(),
                _ => (now / step + 1) * step,
            };
            let act = match cfg {
                // 规则一样也没选中：空名单在搬运规则里是“不限”，这里要的是不搬。
                CoverCfg::Push {
                    keys,
                    rule: Some(_),
                    ..
                } if keys.is_empty() => continue,
                CoverCfg::Push { tier, keys, .. } => {
                    let dir = if pull {
                        Direction::Pull
                    } else {
                        Direction::Push
                    };
                    let mut cover = PushCover::new(*tier, dir);
                    cover.whitelist = keys.clone();
                    Act::Push(cover.resume_at(next))
                }
                CoverCfg::Meter { item, mode, .. } => Act::Meter {
                    item: *item,
                    mode: *mode,
                    next_ms: next,
                },
                _ => continue,
            };
            let run = Run {
                key: (pos, face),
                cfg: cfg.clone(),
                pull,
                act,
                host,
                other: far,
            };
            set.0.insert((pos, face), run);
        }
    }
}
