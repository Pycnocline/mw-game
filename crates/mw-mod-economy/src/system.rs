//! 经济、奖励袋与奖杯运行时系统：工分兑换、保底奖励袋、里程碑与事件发布。

use crate::{codec, commands, ECONOMY_ID};
use mw_economy::{Account, Exchange, Issuer, Trophies, BAGS_JSON, EXCHANGE_JSON};
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::BTreeMap;

pub use crate::model::{
    AccountView, BagIssued, BagOpened, EconomySnapshot, ExchangeBought, TrophyAwarded,
};

/// 管理工分账本、奖励袋发行账本与奖杯记录的运行时系统。
pub struct EconomySystem {
    pub(crate) now_ms: u64,
    pub(crate) day: u32,
    pub(crate) exchange: Exchange,
    pub(crate) issuer: Issuer,
    pub(crate) trophies: Trophies,
    pub(crate) accounts: BTreeMap<u64, (Account, u8)>,
    pub(crate) total_bought: u64,
    pub(crate) total_bags_issued: u64,
    pub(crate) total_bags_opened: u64,
    pub(crate) awarded_ids: Vec<String>,
    pub(crate) dirty: bool,
    pub(crate) queued_bought: Vec<ExchangeBought>,
    pub(crate) queued_issued: Vec<BagIssued>,
    pub(crate) queued_opened: Vec<BagOpened>,
    pub(crate) queued_trophies: Vec<TrophyAwarded>,
}

impl Default for EconomySystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl EconomySystem {
    /// 构造加载内建兑换表与奖励袋表的空经济系统。
    pub fn empty() -> Self {
        let exchange =
            Exchange::from_json(EXCHANGE_JSON).expect("builtin exchange table must be valid");
        let issuer = Issuer::from_json(1, BAGS_JSON, &|_| true, &|_| false)
            .expect("builtin bags table must be valid");
        Self {
            now_ms: 0,
            day: 0,
            exchange,
            issuer,
            trophies: Trophies::default(),
            accounts: BTreeMap::new(),
            total_bought: 0,
            total_bags_issued: 0,
            total_bags_opened: 0,
            awarded_ids: Vec::new(),
            dirty: false,
            queued_bought: Vec::new(),
            queued_issued: Vec::new(),
            queued_opened: Vec::new(),
            queued_trophies: Vec::new(),
        }
    }

    fn wake(&self) -> Wake {
        if self.dirty
            || !self.queued_bought.is_empty()
            || !self.queued_issued.is_empty()
            || !self.queued_opened.is_empty()
            || !self.queued_trophies.is_empty()
        {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for EconomySystem {
    type Snapshot = EconomySnapshot;

    fn name(&self) -> &'static str {
        ECONOMY_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let before = self.snapshot();
        let now = ctx.now_ms();
        if now > self.now_ms {
            self.now_ms = now;
            self.day = self.day.max((now / 1_200_000) as u32);
        }
        for ev in self.queued_bought.drain(..) {
            ctx.emit(ev);
        }
        for ev in self.queued_issued.drain(..) {
            ctx.emit(ev);
        }
        for ev in self.queued_opened.drain(..) {
            ctx.emit(ev);
        }
        for ev in self.queued_trophies.drain(..) {
            ctx.emit(ev);
        }
        if self.dirty || self.snapshot() != before {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, now_ms, payload)
    }

    fn snapshot(&self) -> EconomySnapshot {
        let mut total_coins = 0u64;
        let accounts: Vec<AccountView> = self
            .accounts
            .iter()
            .map(|(&player, (acc, stage))| {
                total_coins = total_coins.saturating_add(acc.coins);
                AccountView {
                    player,
                    coins: acc.coins,
                    stage: *stage,
                }
            })
            .collect();
        EconomySnapshot {
            now_ms: self.now_ms,
            day: self.day,
            account_count: accounts.len(),
            total_coins,
            total_bought: self.total_bought,
            total_bags_issued: self.total_bags_issued,
            total_bags_opened: self.total_bags_opened,
            trophy_count: self.awarded_ids.len(),
            accounts,
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
