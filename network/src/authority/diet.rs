//! 权威饮食表：每名在场玩家的饱腹、营养与用餐历史由服务端独占，写入只经 `mw-mod-diet`
//! 的 `check` / `apply` / `commit`，经 `mw_actions::life::run_life` 编排。
//!
//! 修订与体征表一样跨重启稳定：`稳定修订 = 分片修订 + 本进程修订`（新玩家分片修订为 0），
//! 交接日志用它判断“已含 / 未含”。日志里的域名是 [`JOURNAL_DOMAIN`]，暂存字节是 `DietStage` 的编码。
//! 持久化见 `diet_io`。没有分片的玩家按配置的强度新建（默认与单机一致，轻松强度，没有饱腹条），
//! 分片损坏则拒绝开服。食物定义取自物品表，与单机登记方式相同。

use super::handoff_hook::Part;
use anyhow::{anyhow, ensure, Result};
use mw_items::ItemRegistry;
use mw_mod_diet::{commit, DietRead, DietStage, Diets, FoodInfo, Intensity, PlayerDiet};
use mw_runtime::action::Stage;
use std::collections::{BTreeMap, BTreeSet};

/// 交接日志里的饮食域名。
pub(super) const JOURNAL_DOMAIN: &str = "authority-diet";

/// 启动时读入、尚未有人入场的饮食分片。
pub(super) struct Shard {
    pub(super) diet: PlayerDiet,
    /// 分片里的稳定修订。
    pub(super) rev: u64,
}

/// 饮食状态表加稳定修订与落盘登记。
pub(super) struct DietHost {
    pub(super) state: Diets,
    /// 已入场的玩家（`Diets` 不给遍历）。
    pub(super) present: BTreeSet<u64>,
    /// 每名在线玩家体征与饮食已推进到的游戏时间格（见 `life_tick`），只在内存里。
    pub(super) clock: BTreeMap<u64, u64>,
    /// 读入分片的修订；新玩家为 0。
    base: BTreeMap<u64, u64>,
    /// 已落盘时的本进程修订，与当前不同即为脏。
    pub(super) saved: BTreeMap<u64, u64>,
    pub(super) stored: BTreeMap<u64, Shard>,
    /// 盘上已有分片的玩家，索引域据此写出。
    pub(super) indexed: BTreeSet<u64>,
    /// 自上一推进格起累计的权威活动量（仅内存）。
    pending_activity: BTreeMap<u64, mw_mod_diet::Activity>,
    /// 各玩家上次完成进食的游戏时刻，用于按食物 `eat_ms` 核对最小间隔。
    last_eat_ms: BTreeMap<u64, u64>,
    /// 食物键到进食时长（毫秒）的映射。
    eat_ms: BTreeMap<String, u32>,
}

impl DietHost {
    /// 以启动时读到的分片构造，并登记物品表里所有食物。
    pub(super) fn new(
        items: &ItemRegistry,
        _level: Intensity,
        stored: BTreeMap<u64, Shard>,
    ) -> Self {
        let mut state = Diets::new();
        let mut eat_ms = BTreeMap::new();
        for id in items.ids() {
            let def = items.get(id);
            if let Some(food) = &def.food {
                let info = FoodInfo {
                    satiety: food.satiety,
                    saturation: food.saturation,
                    eat_ms: food.eat_ms,
                    always_edible: food.always_edible,
                    groups: food.groups.clone(),
                };
                eat_ms.insert(def.key.clone(), food.eat_duration_ms());
                state.set_food(def.key.clone(), info);
            }
        }
        Self {
            state,
            present: BTreeSet::new(),
            clock: BTreeMap::new(),
            base: BTreeMap::new(),
            saved: BTreeMap::new(),
            indexed: stored.keys().copied().collect(),
            stored,
            pending_activity: BTreeMap::new(),
            last_eat_ms: BTreeMap::new(),
            eat_ms,
        }
    }

    /// 玩家入场：用已存分片，没有记录才按配置强度新建。已在场则不变。
    pub(super) fn admit(&mut self, player: u64) {
        if self.state.get(player).is_some() {
            return;
        }
        let (diet, base) = match self.stored.remove(&player) {
            Some(s) => (s.diet, s.rev),
            None => (PlayerDiet::fresh(), 0),
        };
        self.state.insert(player, diet);
        self.present.insert(player);
        self.base.insert(player, base);
        self.saved.insert(player, 0);
    }

    pub(super) fn get(&self, player: u64) -> Option<&PlayerDiet> {
        self.state.get(player)
    }

    pub(super) fn record_activity(&mut self, player: u64, act: mw_mod_diet::Activity) {
        if act.is_empty() {
            return;
        }
        self.pending_activity.entry(player).or_default().merge(&act);
    }

    pub(super) fn take_activity(&mut self, player: u64) -> mw_mod_diet::Activity {
        self.pending_activity.remove(&player).unwrap_or_default()
    }

    pub(super) fn sprint_blocked(&self, player: u64) -> bool {
        self.state.limits(player).is_some_and(|l| l.sprint_blocked)
    }

    pub(super) fn food_eat_ms(&self, item: &str) -> u32 {
        self.eat_ms.get(item).copied().unwrap_or(1600)
    }

    pub(super) fn can_eat_at(&self, player: u64, now_ms: u64, eat_ms: u32) -> bool {
        match self.last_eat_ms.get(&player) {
            Some(&last) => now_ms.saturating_sub(last) >= u64::from(eat_ms),
            None => true,
        }
    }

    pub(super) fn mark_ate(&mut self, player: u64, now_ms: u64) {
        self.last_eat_ms.insert(player, now_ms);
    }

    /// 跨重启的稳定修订，新玩家为 0。
    pub(super) fn stable_rev(&self, player: u64) -> u64 {
        self.base.get(&player).copied().unwrap_or(0) + self.state.rev(player)
    }

    /// 给一次核对用的自有副本，创造模式不进食不消耗。
    pub(super) fn view(&self, player: u64, creative: bool) -> Diets {
        let mut view = self.state.clone();
        view.set_creative(player, creative);
        view
    }

    /// 提交已核对的差量（不可失败）。
    pub(super) fn commit(&mut self, stage: DietStage, now_ms: u64) {
        commit(&mut self.state, stage, now_ms);
    }

    /// 差量对应的日志部分；差量不含该玩家（没有变化）时没有。
    pub(super) fn part(&self, player: u64, stage: &DietStage) -> Option<Part> {
        if Stage::is_empty(stage) {
            return None;
        }
        let pre = self.stable_rev(player);
        Some(Part {
            name: JOURNAL_DOMAIN.to_owned(),
            pre,
            post: pre + 1,
            stage: Stage::encode(stage),
        })
    }

    /// 重放：解开日志里的饮食部分并提交。
    pub(super) fn redo(&mut self, player: u64, bytes: &[u8], now_ms: u64) -> Result<()> {
        let stage = <DietStage as Stage>::decode(bytes).map_err(|e| anyhow!("diet: {e}"))?;
        ensure!(
            stage.writes().all(|(p, _)| *p == player),
            "diet stage names another player"
        );
        self.commit(stage, now_ms);
        Ok(())
    }
}

/// `/diet` 回执用的几个数：饱食、上限、饱和（千分）、四类营养与多样性。
pub(super) fn summary(d: &mw_mod_diet::PlayerDiet) -> [u32; 8] {
    let n = d.nutrition(&mw_mod_diet::DietRules {
        nutrients: true,
        variety: true,
    });
    let [g, p, m, k] = n.nutrients.map(u32::from);
    [
        u32::from(d.bar()),
        20,
        d.saturation(),
        g,
        p,
        m,
        k,
        n.variety,
    ]
}
