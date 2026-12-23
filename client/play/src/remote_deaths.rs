//! 联机生物死亡事件去重与最近离场位姿缓存。
//!
//! 离开视野或卸载的生物不会因进入 `recently_gone` 而被绘制；
//! 仅当收到服务端 `MWE1/D` 确认击杀序号后，才转入 `Motions::dying` 播放 1.0 s 死亡动画。

use mw_scene::voxel::actors::ActorRenderInstance;
use mw_world::ChunkPos;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// 一个已解析稳定种类名的远端生物。
pub struct RemoteActor {
    /// 世界内生物编号。
    pub id: u64,
    /// 种类名。
    pub kind: String,
    /// 毫米坐标。
    pub pos_mm: [i32; 3],
    /// 毫米每秒速度。
    pub vel_mm_s: [i32; 3],
    /// 毫度朝向。
    pub yaw_mdeg: i32,
    /// 服务端维护的受伤序号，任何来源的伤害都会让它递增。
    pub hurt_seq: u16,
}

/// 等待晚一轮的死亡通知的短暂缓存时长。
const GONE_TTL: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct RemoteDeaths {
    last_seq: u64,
    recently_gone: BTreeMap<u64, (Instant, ActorRenderInstance)>,
}

impl RemoteDeaths {
    pub(crate) fn remember_gone(&mut self, seen: ActorRenderInstance, now: Instant) {
        self.prune(now);
        self.recently_gone.insert(seen.id, (now, seen));
    }

    pub(crate) fn remember_missing(
        &mut self,
        previous: BTreeMap<u64, mw_runtime::ActorRecord>,
        records: &BTreeMap<u64, mw_runtime::ActorRecord>,
        actors: &crate::actors::ActorsState,
    ) {
        let now = Instant::now();
        for (id, rec) in previous {
            if !records.contains_key(&id) {
                if let (Some(kind), Some(spec)) =
                    (actors.kind_name(rec.kind), actors.spec(rec.kind))
                {
                    let seen =
                        crate::combat_motion::death::render_instance(&rec, kind.to_owned(), &spec);
                    self.remember_gone(seen, now);
                }
            }
        }
    }

    pub(crate) fn prune(&mut self, now: Instant) {
        self.recently_gone
            .retain(|_, (at, _)| now.saturating_duration_since(*at) < GONE_TTL);
    }

    /// 清除被撤销区块内的活跃记录、离场缓存及表现状态，确保卸载立即消失。
    pub(crate) fn revoke_chunk(
        &mut self,
        pos: ChunkPos,
        records: &mut BTreeMap<u64, mw_runtime::ActorRecord>,
        motions: &mut Vec<mw_scene::voxel::actors::ActorMotion>,
        hurt_seqs: &mut BTreeMap<u64, u16>,
    ) -> Vec<u64> {
        let mut revoked: Vec<u64> = records
            .iter()
            .filter(|(_, rec)| crate::remote_life::chunk(rec.pose.pos_mm) == pos)
            .map(|(&id, _)| id)
            .collect();
        records.retain(|_, rec| crate::remote_life::chunk(rec.pose.pos_mm) != pos);
        motions.retain(|a| crate::remote_life::chunk(a.curr_pos_mm) != pos);
        hurt_seqs.retain(|id, _| records.contains_key(id));
        revoked.extend(self.forget_chunk(pos));
        for m in motions {
            if crate::remote_life::chunk(m.prev_pos_mm) == pos {
                m.prev_pos_mm = m.curr_pos_mm;
                m.prev_yaw_mdeg = m.curr_yaw_mdeg;
            }
        }
        revoked
    }

    /// 清除被撤销区块内的离场缓存，返回被清除的生物编号以便同步清掉表现状态。
    pub(crate) fn forget_chunk(&mut self, pos: ChunkPos) -> Vec<u64> {
        let ids: Vec<u64> = self
            .recently_gone
            .iter()
            .filter(|(_, (_, a))| {
                crate::remote_life::chunk(a.pos.map(|v| (v * 1_000.0) as i32)) == pos
            })
            .map(|(&id, _)| id)
            .collect();
        for id in &ids {
            self.recently_gone.remove(id);
        }
        ids
    }

    /// 消费一批 `(seq, actor_id)`，返回尚未处理过的击杀及其缓存位姿（若有）。
    pub(crate) fn take_new(
        &mut self,
        deaths: &[(u64, u64)],
        now: Instant,
    ) -> Vec<(u64, Option<ActorRenderInstance>)> {
        self.prune(now);
        let mut out = Vec::new();
        for &(seq, id) in deaths {
            if seq <= self.last_seq {
                continue;
            }
            self.last_seq = seq;
            let cached = self.recently_gone.remove(&id).map(|(_, seen)| seen);
            out.push((id, cached));
        }
        out
    }
}

impl crate::VoxelGame {
    /// 处理服务端下发的近期击杀 `(seq, actor_id)`，仅对新确认击杀启动 1.0 s 死亡动画。
    pub fn note_remote_deaths(&mut self, deaths: &[(u64, u64)]) {
        let now = Instant::now();
        let fresh = match self.remote_life.as_mut() {
            Some(state) => state.deaths.take_new(deaths, now),
            None => return,
        };
        for (id, cached) in fresh {
            if let Some(seen) = self.seen_actor(id).or(cached) {
                self.dim.actors.motions.mark_dying(id, seen, now);
            }
        }
    }
}
