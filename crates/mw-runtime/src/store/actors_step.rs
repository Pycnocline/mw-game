//! 活跃生物独立计算整数位姿。按编号提交余数、区块索引和增量，保持原有顺序。

use super::actors::{ActorBook, ActorDelta, ActorPose, ActorRecord, ActorSpec};
use super::actors_motion::advance_actor;
use super::blocks::ChunkPos;
use crate::{Handle, Par};
use std::collections::{BTreeMap, BTreeSet};

// 小批量直接在调用线程推进，避免每步构造派发切片。
const PAR_MIN: usize = 256;

struct Motion<'a> {
    rec: &'a mut ActorRecord,
    old: ActorPose,
    rem: [i32; 3],
    speed: i32,
}

impl ActorBook {
    /// 使用纯整数算术推进被动游走，分段与单步推进保持完全一致。
    pub fn step_passive(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        seed: u64,
        specs: &BTreeMap<Handle, ActorSpec>,
    ) -> Vec<ActorDelta> {
        self.step_passive_in_with(now_ms, dt_ms, seed, specs, None, Par::serial())
    }

    /// 仅推进位于 `sim_chunks`（为 `None` 时推进全部活跃个体）内的被动游走生物。
    /// 范围外活跃生物保持原位姿、转向时刻与移动余数，不被停放或移除。
    pub fn step_passive_in(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        seed: u64,
        specs: &BTreeMap<Handle, ActorSpec>,
        sim_chunks: Option<&BTreeSet<ChunkPos>>,
    ) -> Vec<ActorDelta> {
        self.step_passive_in_with(now_ms, dt_ms, seed, specs, sim_chunks, Par::serial())
    }

    /// 使用本局的模拟预算推进生物。仅位姿计算可以并行，跨区更新与观察者的增量按编号提交。
    pub fn step_passive_with(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        seed: u64,
        specs: &BTreeMap<Handle, ActorSpec>,
        par: Par<'_>,
    ) -> Vec<ActorDelta> {
        self.step_passive_in_with(now_ms, dt_ms, seed, specs, None, par)
    }

    /// 使用本局模拟预算推进位于 `sim_chunks` 内的活跃生物。
    pub fn step_passive_in_with(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        seed: u64,
        specs: &BTreeMap<Handle, ActorSpec>,
        sim_chunks: Option<&BTreeSet<ChunkPos>>,
        par: Par<'_>,
    ) -> Vec<ActorDelta> {
        let end_ms = now_ms.saturating_add(dt_ms);
        if end_ms == now_ms {
            return Vec::new();
        }
        let (mut moved, mut deltas) = (Vec::new(), Vec::new());
        let compute = |job: &mut Motion<'_>| {
            advance_actor(job.rec, &mut job.rem, now_ms, end_ms, seed, job.speed)
        };
        let mut commit = |job: Motion<'_>, rem: &mut BTreeMap<u64, [i32; 3]>| {
            let ActorRecord { id, pose, .. } = *job.rec;
            if job.rem == [0; 3] {
                rem.remove(&id);
            } else {
                rem.insert(id, job.rem);
            }
            if pose != job.old {
                let (from, to) = (job.old.chunk(), pose.chunk());
                if from != to {
                    moved.push((id, from, to));
                }
                deltas.push(ActorDelta::Moved { id, pose });
            }
        };
        let parallel = self.active.len() >= PAR_MIN && par.pool.is_some();
        let mut jobs = Vec::with_capacity(if parallel { self.active.len() } else { 0 });
        for (&id, rec) in &mut self.active {
            if sim_chunks.is_some_and(|set| !set.contains(&rec.pose.chunk())) {
                continue;
            }
            let Some(spec) = specs.get(&rec.kind) else {
                continue;
            };
            let mut job = Motion {
                old: rec.pose,
                rec,
                rem: self.rem.get(&id).copied().unwrap_or_default(),
                speed: spec.speed_mm_s,
            };
            if parallel {
                jobs.push(job);
            } else {
                compute(&mut job);
                commit(job, &mut self.rem);
            }
        }
        if parallel {
            par.each(&mut jobs, compute);
            for job in jobs {
                commit(job, &mut self.rem);
            }
        }
        for (id, old_chunk, new_chunk) in moved {
            self.detach_chunk(old_chunk, id);
            self.by_chunk.entry(new_chunk).or_default().insert(id);
        }
        deltas
    }
}
