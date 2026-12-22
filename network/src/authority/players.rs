//! 权威玩家表：每名玩家的背包与位姿由服务端独占，客户端只能经命令改变。
//!
//! 状态放在宿主（模拟线程）里，写入走 `mw-mod-player` 的 `check` / `apply` / `commit`，
//! 持久化走 `mw-player-store` 的分片。首次登录建新玩家，已登记分片损坏则拒绝该玩家。

use anyhow::{anyhow, bail, Result};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_player::{
    commit, Intent, Mode, Op, PlayerCore, PlayerDomain, PlayerStage, PlayersState, Pose, Respawn,
};
use mw_player_store::{Mode as StoreMode, PlayerState, Respawn as StoreRespawn};
use mw_runtime::{Domain, ResKey};
use mw_session::PlayerId;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 分片里本域暂不接管的字段，原样搬运。
#[derive(Clone, Debug, Default)]
struct Carry {
    health: u32,
    air_ms: u32,
    diet: Vec<u8>,
    /// 读入分片的修订。本进程的修订在其上累加，保证存盘修订不倒退。
    base_rev: u64,
    /// 所在维度标识；空串读作主维度。
    dimension: String,
    /// 各维度的上次离开位置，随分片存盘。
    at: BTreeMap<String, [f64; 3]>,
    /// 换维等不经过玩家域差量的变化次数，计入稳定修订与脏判定。
    extra_rev: u64,
}

/// 全体在场玩家。
pub(super) struct Players {
    pub(super) state: PlayersState,
    pub(super) reg: Arc<ItemRegistry>,
    /// 合成格用的配方表，与 `state` 里的是同一份；单次操作的玩家副本据此核对取成品。
    pub(super) recipes: Arc<RecipeRegistry>,
    carry: BTreeMap<u64, Carry>,
    /// 已落盘的本进程修订，与当前修订不同即为脏。
    saved: BTreeMap<u64, u64>,
}

impl Players {
    pub(super) fn new(reg: Arc<ItemRegistry>, recipes: Arc<RecipeRegistry>) -> Self {
        let mut state = PlayersState::new(reg.clone());
        state.set_recipes(recipes.clone());
        Self {
            state,
            reg,
            recipes,
            carry: BTreeMap::new(),
            saved: BTreeMap::new(),
        }
    }

    pub(super) fn registry(&self) -> &ItemRegistry {
        self.state.registry()
    }

    pub(super) fn is_present(&self, player: PlayerId) -> bool {
        self.state.core(player.0).is_some()
    }

    #[cfg(test)]
    pub(super) fn core(&self, player: PlayerId) -> Option<&PlayerCore> {
        self.state.core(player.0)
    }

    pub(super) fn rev(&self, player: PlayerId) -> u64 {
        self.state.rev(player.0)
    }

    /// 当前背包第 `slot` 格里的物品内容。
    pub(super) fn held_in(&self, player: PlayerId, slot: u16) -> Option<mw_vault_host::Carried> {
        let core = self.state.core(player.0)?;
        let stack = core.active().inv.get(usize::from(slot))?;
        Some(mw_vault_host::Carried::of(self.registry(), stack))
    }

    /// 玩家入场：用已存分片或新建的状态。已在场则不变。
    pub(super) fn admit(
        &mut self,
        player: PlayerId,
        stored: Option<PlayerState>,
        spawn: [f64; 3],
        now_ms: u64,
    ) {
        if self.is_present(player) {
            return;
        }
        let (core, carry) = match stored {
            Some(s) => from_store(s),
            None => (
                PlayerCore::new(Pose {
                    pos: spawn,
                    yaw: 0.0,
                    pitch: 0.0,
                }),
                Carry {
                    health: 20,
                    air_ms: 10_000,
                    dimension: mw_player_store::MAIN_DIMENSION.to_owned(),
                    ..Carry::default()
                },
            ),
        };
        let fresh = carry.base_rev == 0;
        self.carry.insert(player.0, carry);
        let rev = self.state.insert(player.0, core, now_ms);
        // 新玩家需要一次首存；读自分片的玩家入场时不算脏。
        self.saved.insert(player.0, if fresh { 0 } else { rev });
    }

    /// 核对并算出一个操作的暂存差量，不改状态。拒绝时返回错误。
    pub(super) fn plan(
        &self,
        player: PlayerId,
        op: Op,
        expect_rev: Option<u64>,
    ) -> Result<PlayerStage> {
        let intent = Intent {
            player: player.0,
            expect_rev,
            op,
        };
        let checked =
            PlayerDomain::check(&self.state, &intent).map_err(|r| anyhow!("rejected: {r:?}"))?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(&self.state, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("rejected: {r:?}"))?;
        Ok(stage)
    }

    /// 几步背包操作记进同一份差量，任何一步做不成整份作废。
    pub(super) fn plan_all(&self, player: PlayerId, ops: Vec<Op>) -> Result<PlayerStage> {
        let mut stage = PlayerStage::default();
        for op in ops {
            let intent = Intent {
                player: player.0,
                expect_rev: None,
                op,
            };
            let checked = PlayerDomain::check(&self.state, &intent)
                .map_err(|r| anyhow!("rejected: {r:?}"))?;
            PlayerDomain::apply(&self.state, &mut stage, &checked.plan)
                .map_err(|r| anyhow!("rejected: {r:?}"))?;
        }
        Ok(stage)
    }

    /// 提交已核对的差量（不可失败），返回该玩家的新修订。
    pub(super) fn commit_player(
        &mut self,
        player: PlayerId,
        stage: PlayerStage,
        now_ms: u64,
    ) -> u64 {
        commit(&mut self.state, stage, now_ms);
        self.state.rev(player.0)
    }

    /// 跨重启稳定的修订：分片修订加本进程内的增量，交接日志用它判断“已含/未含”。
    pub(super) fn stable_rev(&self, player: PlayerId) -> u64 {
        let (base, extra) = self
            .carry
            .get(&player.0)
            .map_or((1, 0), |c| (c.base_rev.max(1), c.extra_rev));
        base + self.state.rev(player.0).saturating_sub(1) + extra
    }

    /// 脏判定用的标记：玩家域修订加换维次数。
    fn mark(&self, id: u64) -> u64 {
        self.state.rev(id) + self.carry.get(&id).map_or(0, |c| c.extra_rev)
    }

    /// 发放物品的差量，物品名接受省略 `base:` 的写法。不改状态。
    pub(super) fn plan_give(
        &self,
        player: PlayerId,
        item: &str,
        count: u32,
    ) -> Result<PlayerStage> {
        // 物品表里基础物品不带命名空间，命令里两种写法都接受。
        let bare = item.strip_prefix("base:").unwrap_or(item);
        let Some(key) = [item, bare]
            .into_iter()
            .find(|k| self.state.registry().id(k).is_some())
        else {
            bail!("unknown item {item}");
        };
        let op = Op::Give {
            key: ResKey {
                item: key.to_owned(),
                data: Vec::new(),
            },
            count,
        };
        self.plan(player, op, None)
    }

    /// 发放物品的便捷入口，物品名接受省略 `base:` 的写法。
    #[cfg(test)]
    pub(super) fn give(
        &mut self,
        player: PlayerId,
        item: &str,
        count: u32,
        now_ms: u64,
    ) -> Result<u64> {
        let stage = self.plan_give(player, item, count)?;
        Ok(self.commit_player(player, stage, now_ms))
    }

    /// 自上次落盘以来变化的玩家快照。
    pub(super) fn dirty(&self) -> Vec<(PlayerState, u64)> {
        self.state
            .ids()
            .filter(|id| self.saved.get(id) != Some(&self.mark(*id)))
            .filter_map(|id| {
                let core = self.state.core(id)?;
                let carry = self.carry.get(&id)?;
                let rev = self.state.rev(id);
                Some((to_store(id, core, carry, rev), self.mark(id)))
            })
            .collect()
    }

    /// 落盘成功后登记已存修订。
    pub(super) fn mark_saved(&mut self, saved: &[(PlayerState, u64)]) {
        for (s, rev) in saved {
            self.saved.insert(s.player.0, *rev);
        }
    }
}

fn from_store(s: PlayerState) -> (PlayerCore, Carry) {
    let core = PlayerCore {
        mode: match s.mode {
            StoreMode::Survival => Mode::Survival,
            StoreMode::Creative => Mode::Creative,
        },
        pose: Pose {
            pos: s.position,
            yaw: s.yaw,
            pitch: s.pitch,
        },
        respawn: s.respawn.map(|r| Respawn {
            pos: r.position,
            bed: r.bed,
        }),
        survival: s.survival,
        creative: s.creative,
    };
    let carry = Carry {
        health: s.health,
        air_ms: s.air_ms,
        diet: s.diet,
        base_rev: s.revision.max(1),
        dimension: s.dimension,
        at: s.at.into_iter().collect(),
        extra_rev: 0,
    };
    (core, carry)
}

fn to_store(id: u64, core: &PlayerCore, carry: &Carry, rev: u64) -> PlayerState {
    PlayerState {
        player: PlayerId(id),
        // 读入时 insert 把本进程修订记为 1，所以存盘修订 = 分片修订 + 本进程修订 - 1。
        revision: carry.base_rev.max(1) + rev.saturating_sub(1) + carry.extra_rev,
        position: core.pose.pos,
        yaw: core.pose.yaw,
        pitch: core.pose.pitch,
        respawn: core.respawn.map(|r| StoreRespawn {
            position: r.pos,
            bed: r.bed,
        }),
        mode: match core.mode {
            Mode::Survival => StoreMode::Survival,
            Mode::Creative => StoreMode::Creative,
        },
        survival: core.survival.clone(),
        creative: core.creative.clone(),
        health: carry.health,
        air_ms: carry.air_ms,
        diet: carry.diet.clone(),
        dimension: if carry.dimension.is_empty() {
            mw_player_store::MAIN_DIMENSION.to_owned()
        } else {
            carry.dimension.clone()
        },
        at: carry.at.iter().map(|(k, v)| (k.clone(), *v)).collect(),
    }
}

mod dims;
#[cfg(test)]
mod tests;
