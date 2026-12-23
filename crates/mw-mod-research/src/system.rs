//! 研究解锁运行时系统：研究队列推进、算力分配、解锁事件与快照。

use crate::{codec, commands, RESEARCH_ID};
use mw_research::{BenchInput, Lab, Pause, ResearchGraph};
use mw_runtime::Coord;
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::model::{JobView, ResearchSnapshot, ResearchUnlocked, Wanted};

/// 管理研究图、实验台任务、样品库存与算力分配的运行时系统。
pub struct ResearchSystem {
    pub(crate) now_ms: u64,
    pub(crate) graph_text: String,
    pub(crate) graph: ResearchGraph,
    pub(crate) lab: Lab,
    pub(crate) compute_per_s: u64,
    pub(crate) power_tier: u8,
    pub(crate) benches: BTreeMap<u32, bool>,
    pub(crate) materials: BTreeMap<String, u32>,
    pub(crate) last_pauses: Vec<(u32, Pause)>,
    /// `compute_feed` 中完成、等下一次推进发布的解锁事件。
    pub(crate) finished: Vec<ResearchUnlocked>,
    /// 研究看板方块的位置。
    pub(crate) terminals: BTreeSet<[Coord; 3]>,
    pub(crate) dirty: bool,
}

impl Default for ResearchSystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl ResearchSystem {
    /// 构造默认空研究图的研究系统。
    pub fn empty() -> Self {
        let graph = ResearchGraph::parse("").expect("empty research graph is valid");
        Self {
            now_ms: 0,
            graph_text: String::new(),
            lab: Lab::new(graph.clone()),
            graph,
            compute_per_s: 0,
            power_tier: 0,
            benches: BTreeMap::new(),
            materials: BTreeMap::new(),
            last_pauses: Vec::new(),
            finished: Vec::new(),
            terminals: BTreeSet::new(),
            dirty: false,
        }
    }

    pub(crate) fn has_active_jobs(&self) -> bool {
        self.benches.keys().any(|&b| self.lab.job(b).is_some())
    }

    /// 推进实验室 `dt_ms`，算力按 `compute_per_s` 分给各研究台。
    fn run_lab(&mut self, dt_ms: u64, compute_per_s: u64) {
        let inputs: Vec<BenchInput> = self
            .benches
            .iter()
            .map(|(&bench, &sample_present)| BenchInput {
                bench,
                sample_present,
            })
            .collect();
        let step = self.lab.advance(dt_ms, compute_per_s, &inputs);
        self.last_pauses = step.pauses;
        for research_id in step.finished {
            let unlocks = self
                .graph
                .get(&research_id)
                .map(|n| n.unlocks.clone())
                .unwrap_or_default();
            self.finished.push(ResearchUnlocked {
                research_id,
                unlocks,
            });
        }
        self.benches.retain(|&b, _| self.lab.job(b).is_some());
    }

    /// 按量投入算力点（机房完成批次时给出），与游戏时间步长无关；没有任务时点数作废。
    pub(crate) fn feed_compute(&mut self, points: u64) {
        // 一次投入按 1000 毫秒、每秒 `points` 点结算，恰好是 `points` 点。
        self.run_lab(1000, points);
        self.dirty = true;
    }

    /// 现在能开题的研究。研究台编号取节点在分层序列里的下标，固定且互不相同。
    fn wanted(&self) -> Vec<Wanted> {
        let done = self.lab.done();
        let queued: BTreeSet<&str> = self
            .benches
            .keys()
            .filter_map(|&b| self.lab.job(b).map(|j| j.research.as_str()))
            .collect();
        self.graph
            .layers()
            .into_iter()
            .flatten()
            .zip(1u32..)
            .filter(|(id, _)| self.graph.available(id, done) && !queued.contains(id))
            .filter_map(|(id, bench)| {
                let node = self.graph.get(id)?;
                Some(Wanted {
                    research: id.to_string(),
                    name: node.name.clone(),
                    sample: node.sample.clone()?,
                    bench,
                })
            })
            .collect()
    }

    fn wake(&self) -> Wake {
        if self.dirty
            || (!self.benches.is_empty() && self.compute_per_s > 0 && self.has_active_jobs())
        {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for ResearchSystem {
    type Snapshot = ResearchSnapshot;

    fn name(&self) -> &'static str {
        RESEARCH_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let dt = now.saturating_sub(self.now_ms);
        // 快照含 now_ms：dt > 0 必然改变快照；dt == 0 不改任何状态，只剩命令留下的脏标记。
        let advanced = dt > 0;
        if advanced {
            self.run_lab(dt, self.compute_per_s);
            self.now_ms = now;
        }
        for event in self.finished.drain(..) {
            ctx.emit(event);
        }
        if self.dirty || advanced {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        // 零算力时即使有任务也会休眠。恢复时从命令生效时刻开始计费，
        // 避免把整个停机期按新算力补算。拒绝的命令不能推进存档内时钟。
        let idle = self.compute_per_s == 0 || !self.has_active_jobs();
        let output = commands::exec_cmd(self, payload)?;
        if idle {
            self.now_ms = self.now_ms.max(now_ms);
        }
        Ok(output)
    }

    fn snapshot(&self) -> ResearchSnapshot {
        let done: Vec<String> = self.lab.done().iter().map(str::to_string).collect();
        let unlocked_recipes: Vec<String> = self
            .graph
            .unlocked_recipes(self.lab.done())
            .into_iter()
            .map(str::to_string)
            .collect();
        let active_jobs: Vec<JobView> = self
            .benches
            .iter()
            .filter_map(|(&bench, &sample_present)| {
                let job = self.lab.job(bench)?;
                Some(JobView {
                    bench,
                    research: job.research.clone(),
                    progress_milli: job.progress_milli,
                    sample_present,
                })
            })
            .collect();
        let name_of = |id: &str| {
            self.graph
                .get(id)
                .map_or_else(|| id.to_string(), |n| n.name.clone())
        };
        let active_names = active_jobs
            .iter()
            .map(|j| {
                let cost = self.graph.get(&j.research).map_or(0, |n| n.cost);
                (name_of(&j.research), cost)
            })
            .collect();
        let done_names = done.iter().map(|id| name_of(id)).collect();
        let materials = self
            .materials
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        ResearchSnapshot {
            now_ms: self.now_ms,
            compute_per_s: self.compute_per_s,
            power_tier: self.power_tier,
            done_count: done.len(),
            done,
            unlocked_recipes,
            active_jobs,
            last_pauses: self.last_pauses.clone(),
            materials,
            wanted: self.wanted(),
            active_names,
            done_names,
            terminals: self.terminals.iter().copied().collect(),
            locked_places: self
                .graph
                .locked_places(self.lab.done())
                .into_iter()
                .map(str::to_string)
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
