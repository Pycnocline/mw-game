//! 后期规则的运行时状态：钱包、限购缩放、收藏、任务门槛、后期任务账本与提交观察台。
use crate::EconomySystem;
use mw_economy::tools_coin_exchange_later::{
    gate_open, scaled_exchange, Prefs, Row, SortBy, WalletKind, Wallets,
};
use mw_economy::tools_quest_guidance_later::TaskBoard;
use mw_economy::tools_reward_bags_later::BoostLedger;
use mw_economy::{BagId, Book, Exchange};
use std::collections::{BTreeMap, BTreeSet};

/// 后期规则状态，全部随系统一起克隆、存档。
#[derive(Clone, Default)]
pub(crate) struct LaterState {
    /// 队伍钱包余额。
    pub team_coins: u64,
    /// 当前选中队伍钱包的玩家。
    pub team_selected: BTreeSet<u64>,
    /// 在线队友数，0 按 1 人计。
    pub online: u32,
    /// 每个玩家的收藏与显示偏好。
    pub prefs: BTreeMap<u64, Prefs>,
    /// 兑换条目的任务门槛：条目 -> 必须完成的任务。
    pub gates: BTreeMap<String, Vec<String>>,
    /// 后期任务账本。
    pub board: TaskBoard,
    /// 已解锁的配方。
    pub unlocked: BTreeSet<String>,
    /// 已强化的一级奖励袋。
    pub boosted: BTreeSet<BagId>,
    /// 提交与观察台：编号 -> （目标机器，是否已观察到）。
    pub stations: BTreeMap<String, (String, bool)>,
    /// 内部事件与签发序号，从 2^63 起，与外部事件号分开。
    pub seq: u64,
}

/// 用玩家选中的钱包，按在线人数缩放后的限额兑换；任务门槛未完成时拒绝。
pub(crate) fn buy(
    sys: &mut EconomySystem,
    player: u64,
    entry: &str,
    times: u32,
) -> Result<(String, u32), String> {
    let (acc, stage) = sys.accounts.get_mut(&player).ok_or("玩家尚未建账")?;
    let later = &mut sys.later;
    if let Some(req) = later.gates.get(entry) {
        if !gate_open(req, &sys.book) {
            return Err("兑换条目的任务门槛未完成".into());
        }
    }
    let mut w = Wallets::new(acc.coins, later.team_coins);
    w.selected = later.selected(player);
    let ex = scaled_exchange(&sys.exchange, later.online);
    let out = w
        .buy(&ex, acc, entry, times, *stage, sys.day)
        .map_err(|e| format!("兑换失败：{e:?}"))?;
    acc.coins = w.personal;
    later.team_coins = w.team;
    Ok(out)
}

pub(crate) const INTERNAL_BASE: u64 = 1 << 63;

impl LaterState {
    pub fn ledger(&self) -> BoostLedger {
        let mut l = BoostLedger::default();
        for b in &self.boosted {
            let _ = l.boost(*b);
        }
        l
    }

    pub fn next_id(&mut self) -> Result<u64, String> {
        let id = INTERNAL_BASE.checked_add(self.seq).ok_or("内部序号溢出")?;
        self.seq += 1;
        Ok(id)
    }

    pub fn selected(&self, player: u64) -> WalletKind {
        if self.team_selected.contains(&player) {
            WalletKind::Team
        } else {
            WalletKind::Personal
        }
    }

    /// 搜索：只列门槛已开的条目；名称暂取条目标识。
    pub fn search(
        &self,
        ex: &Exchange,
        book: &Book,
        player: u64,
        sort: SortBy,
        query: &str,
    ) -> Vec<String> {
        let rows: Vec<Row> = ex
            .entries
            .iter()
            .filter(|e| self.gates.get(&e.id).is_none_or(|r| gate_open(r, book)))
            .map(|e| Row {
                id: e.id.clone(),
                name: e.id.clone(),
                price: e.price,
            })
            .collect();
        let prefs = self.prefs.get(&player).cloned().unwrap_or_default();
        mw_economy::tools_coin_exchange_later::search(&rows, query, sort, &prefs)
            .into_iter()
            .map(|r| r.id.clone())
            .collect()
    }
}
