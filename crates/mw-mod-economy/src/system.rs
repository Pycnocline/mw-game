//! 经济、奖励袋与奖杯运行时系统：工分兑换、保底奖励袋、里程碑与事件发布。

use crate::{codec, commands, ECONOMY_ID};
use mw_economy::{Account, Exchange, Issuer, Trophies, BAGS_JSON, EXCHANGE_JSON};
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::BTreeMap;

pub use crate::model::{
    AccountView, BagIssued, BagOpened, EconomySnapshot, ExchangeBought, TrophyAwarded,
};

/// 管理工分账本、奖励袋发行账本与奖杯记录的运行时系统。
#[derive(Clone)]
pub struct EconomySystem {
    pub(crate) book: mw_economy::Book,
    pub(crate) pockets: BTreeMap<u64, crate::actions::Pocket>,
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
    pub(crate) later: crate::later::LaterState,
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
        Self::seeded(1)
    }
    pub(crate) fn seeded(seed: u64) -> Self {
        let exchange =
            Exchange::from_json(EXCHANGE_JSON).expect("builtin exchange table must be valid");
        let issuer = Issuer::from_json(
            seed,
            BAGS_JSON,
            &|k| {
                matches!(
                    k,
                    "torch" | "coal" | "pouch" | "charcoal" | "strap" | "leather_pack"
                )
            },
            &|k| matches!(k, "crusher" | "steel_plate"),
        )
        .expect("builtin bags table must be valid");
        Self {
            now_ms: 0,
            day: 0,
            exchange,
            issuer,
            trophies: Trophies::new([(
                crate::CHALLENGE.into(),
                mw_economy::Challenge::LowEnergy { limit: 10000 },
            )]),
            book: mw_economy::Book::default(),
            pockets: BTreeMap::new(),
            accounts: BTreeMap::new(),
            total_bought: 0,
            total_bags_issued: 0,
            total_bags_opened: 0,
            awarded_ids: Vec::new(),
            later: Default::default(),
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
        } else if !self.accounts.is_empty() && self.day < u32::MAX {
            Wake::At((u64::from(self.day) + 1) * 1_200_000)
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
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        if now > self.now_ms {
            self.now_ms = now;
            self.day = self
                .day
                .max(u32::try_from(now / 1_200_000).unwrap_or(u32::MAX));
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
        self.dirty = false;
        ctx.changed();
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.command_as(0, now_ms, payload)
    }
    fn command_as(&mut self, who: u64, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        if now < self.now_ms {
            return Err("账本时钟倒退".into());
        }
        let text = std::str::from_utf8(payload).map_err(|_| "账本命令不是文本")?;
        let args = text.split_ascii_whitespace().collect::<Vec<_>>();
        let mut next = self.clone();
        next.now_ms = now;
        next.day = next
            .day
            .max(u32::try_from(now / 1_200_000).unwrap_or(u32::MAX));
        let output = match args.as_slice() {
            ["bag_issue", id, ..] if crate::actions::reserved(id)? => {
                return Err("任务签发序号已保留".into())
            }
            [op, ..] if crate::later_host::is_op(op) => {
                crate::later_host::exec(&mut next, who, &args)?
            }
            [op, ..] if crate::later_cmds::is_op(op) => {
                crate::later_cmds::exec(&mut next, who, &args)?
            }
            ["buy", player, _, _] | ["bag_open", player, _, _, _]
                if who != 0 && player.parse::<u64>() != Ok(who) =>
            {
                return Err("无权操作他人账户".into())
            }
            ["buy", _, _, _] | ["bag_open", _, _, _, _] => {
                commands::exec_cmd(&mut next, now, payload)?
            }
            ["observe" | "finish" | "energy", ..] if who == 0 => next.action(who, &args)?,
            _ if who == 0 => commands::exec_cmd(&mut next, now, payload)?,
            _ => next.action(who, &args)?,
        };
        *self = next;
        Ok(output)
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
            team_coins: self.later.team_coins,
            unlocked_recipes: self.later.unlocked.clone(),
            later_goals: self.later_goals(),
            accounts,
            players: self.player_views(),
            goals: self.goals(),
            trophies: self
                .awarded_ids
                .iter()
                .filter_map(|k| self.trophies.award(k).cloned())
                .collect(),
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
