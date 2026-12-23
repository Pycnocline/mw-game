//! 服务端的村庄：村民记录、每人一份工分、走远的村民往回走。
//! 规则在 `mw-village`，物品收付在 `exec_village`；这里只管状态与存档。

use super::{ActorOp, ActorsRead, Wildlife};
use anyhow::{anyhow, Context, Result};
use mw_runtime::{ActorDelta, ActorPose, ActorSpec, Residency, StateStore};
use mw_village::{VillageState, VILLAGER_KIND};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 存档域，也是日志里的域名。
pub(in crate::authority) const DOMAIN: &str = "authority-village";

pub(super) const VILLAGER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 300,
    height_mm: 1_700,
    speed_mm_s: 700,
    residency: Residency::Persistent,
};
/// 离落脚点超过这么多格就往回走，与单机一致。
const ROAM: f32 = 5.0;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::authority) struct Village {
    /// 每次变更加一，日志重放按它判断一条记录是否已经包含。
    pub(in crate::authority) rev: u64,
    pub(in crate::authority) state: VillageState,
    /// 各玩家的工分。`state.coins` 平时为零，询价和落账时临时换入。
    pub(in crate::authority) purses: BTreeMap<u64, u64>,
    /// 下一次查附近小村的游戏时刻。
    #[serde(skip)]
    pub(in crate::authority) checked_ms: u64,
}

impl Village {
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        match store.read_state(DOMAIN)? {
            Some(bytes) => Self::decode(&bytes),
            None => Ok(Self::default()),
        }
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.rev > 0 || !self.state.is_empty() {
            store.write_state(DOMAIN, &self.encode())?;
        }
        Ok(())
    }

    pub(in crate::authority) fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("只含字符串键与整数")
    }

    pub(in crate::authority) fn decode(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))
    }

    /// 这名玩家看到的村庄：工分换成他自己的。
    pub(in crate::authority) fn seen_by(&self, player: u64) -> VillageState {
        let mut state = self.state.clone();
        state.coins = self.purses.get(&player).copied().unwrap_or(0);
        state
    }
}

impl Wildlife {
    /// 在 `pos_mm` 生成一位村民，返回生物编号。
    pub(in crate::authority) fn spawn_villager(&mut self, pos_mm: [i32; 3]) -> Result<u64> {
        let op = ActorOp::SpawnWith {
            kind: VILLAGER_KIND.to_owned(),
            pos_mm,
            residency: Residency::Persistent,
        };
        self.run_actor_op(op)
            .into_iter()
            .find_map(|d| match d {
                ActorDelta::Spawned(rec) => Some(rec.id),
                _ => None,
            })
            .context("spawn refused")
    }

    /// 活动中的村民的位姿。
    pub(in crate::authority) fn villager_pose(&self, id: u64) -> Option<ActorPose> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .find(|r| r.id == id && names.name(r.kind) == Some(VILLAGER_KIND))
            .map(|r| r.pose)
    }

    pub(super) fn tend_villagers(&mut self) {
        let now = self.actors.clock_ms();
        let names = self.actors.names();
        let astray: Vec<(u64, ActorPose)> = self
            .actors
            .book()
            .active()
            .filter(|r| names.name(r.kind) == Some(VILLAGER_KIND))
            .filter_map(|r| {
                let home = self.village.state.member(r.id)?.home;
                let d = [0, 2].map(|i| home[i] as f32 + 0.5 - r.pose.pos_mm[i] as f32 / 1000.0);
                let far = d[0].hypot(d[1]);
                let speed = VILLAGER_SPEC.speed_mm_s as f32;
                let vy = r.pose.vel_mm_s[1];
                let vel = [(d[0] / far * speed) as i32, vy, (d[1] / far * speed) as i32];
                let yaw = d[0].atan2(d[1]).to_degrees().rem_euclid(360.0);
                (far > ROAM && r.pose.vel_mm_s != vel).then_some((
                    r.id,
                    ActorPose {
                        vel_mm_s: vel,
                        yaw_mdeg: (yaw * 1000.0) as i32 % 360_000,
                        ..r.pose
                    },
                ))
            })
            .collect();
        for (id, pose) in astray {
            self.run_actor_op(ActorOp::SetPose { id, pose });
            self.run_actor_op(ActorOp::SetNextTurn {
                id,
                next_turn_ms: now + 2_000,
            });
        }
    }
}
