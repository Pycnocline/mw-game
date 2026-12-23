//! 联机的蓝图与批量套配方。复制、粘贴、套配方拆成一格一格的活儿：放方块走联机放置，
//! 读写机器设置走机器查询与工厂命令。够不着或还看不见的格留着，走近了自动做。
//!
//! 服务端照常核对触达、视线、背包与权限；本机只决定什么时候发。按清除键丢掉没做完的活儿。

use crate::survival::{Mode, Survival};
use crate::VoxelGame;
use mw_gear::tools_blueprint_later::{Blueprint, Selection};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};
use std::collections::BTreeMap;

/// 一帧最多放几格。
const PLACES_PER_FRAME: usize = 4;
/// 同时在查的机器数。
const QUERIES_IN_FLIGHT: usize = 8;
/// 刚放下的机器服务端要过一刻才认得，隔这么久再问。
const SETTLE_MS: u32 = 600;
/// 一台机器问几次还认不出就放弃。
const MAX_TRIES: u8 = 8;

/// 一格上还没做完的活儿。
#[derive(Clone, Debug)]
pub(crate) enum Job {
    /// 放下这种方块。
    Place { pos: BlockPos, block: String },
    /// 套上设置文字。`wait_ms` 倒数完才问。
    Setup {
        pos: BlockPos,
        lines: Vec<String>,
        wait_ms: u32,
        tries: u8,
    },
    /// 读设置记进蓝图第 `index` 格。
    Read { pos: BlockPos, index: u32 },
}

impl Job {
    fn pos(&self) -> BlockPos {
        match self {
            Self::Place { pos, .. } | Self::Setup { pos, .. } | Self::Read { pos, .. } => *pos,
        }
    }
}

fn setup(pos: BlockPos, lines: Vec<String>) -> Job {
    Job::Setup {
        pos,
        lines,
        wait_ms: SETTLE_MS,
        tries: 0,
    }
}

impl super::Edits {
    /// 有读设置的查询还在途中。
    fn reading(&self) -> bool {
        let read = |a: &super::quick::Ask| matches!(a, super::quick::Ask::Read { .. });
        self.sync.quick.values().any(read)
    }
}

impl VoxelGame {
    fn jobs(&mut self) -> Option<&mut Vec<Job>> {
        Some(&mut self.remote_edits.as_mut()?.sync.jobs)
    }

    /// 丢掉没做完的活儿。
    pub(crate) fn clear_remote_jobs(&mut self) {
        if let Some(jobs) = self.jobs() {
            jobs.clear();
        }
    }

    /// 蓝图里机器和管件的设置要向服务端一格格读。
    pub(crate) fn read_remote_settings(&mut self, a: BlockPos, b: BlockPos, bp: &Blueprint) {
        let area = Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z]);
        let mut reads = Vec::new();
        for y in 0..bp.size[1] {
            for z in 0..bp.size[2] {
                for x in 0..bp.size[0] {
                    let pos = BlockPos::new(area.min[0], area.min[1], area.min[2])
                        .offset([x as i32, y as i32, z as i32]);
                    if let Some(index) = bp.index([x, y, z]).filter(|_| self.may_be_machine(pos)) {
                        reads.push(Job::Read {
                            pos,
                            index: index as u32,
                        });
                    }
                }
            }
        }
        if let Some(jobs) = self.jobs() {
            jobs.retain(|j| !matches!(j, Job::Read { .. }));
            jobs.extend(reads);
        }
    }

    /// 蓝图里还有没读完的设置。
    pub(crate) fn still_reading(&mut self) -> bool {
        let asked = self.remote_edits.as_ref().is_some_and(|e| e.reading());
        asked
            || self
                .jobs()
                .is_some_and(|j| j.iter().any(|j| matches!(j, Job::Read { .. })))
    }

    fn may_be_machine(&self, pos: BlockPos) -> bool {
        let block = self.dim.streamer.world().block(pos);
        if block.is_none_or(|b| b == AIR) {
            return false;
        }
        let at = glam::IVec3::new(pos.x, pos.y, pos.z);
        self.pick_remote_window(Some(mw_player::UseAction::Use(at)))
            .opened
            .is_some()
    }

    /// 把蓝图排成活儿。返回（要放的格数，放不了的格数，背包缺的料）。
    pub(crate) fn queue_remote_paste(
        &mut self,
        bp: &Blueprint,
        origin: BlockPos,
        survival: Option<&Survival<'_>>,
    ) -> (u32, u32, BTreeMap<String, u32>) {
        let paid = survival.filter(|s| s.mode == Mode::Survival);
        let mut left = BTreeMap::new();
        let (mut queued, mut skipped) = (0, 0);
        let mut missing = BTreeMap::new();
        let mut jobs = Vec::new();
        for y in 0..bp.size[1] {
            for z in 0..bp.size[2] {
                for x in 0..bp.size[0] {
                    let Some(name) = bp.block_at([x, y, z]) else {
                        continue;
                    };
                    let pos = origin.offset([x as i32, y as i32, z as i32]);
                    let id = self.registry.lookup(name);
                    let taken = self
                        .dim
                        .streamer
                        .world()
                        .block(pos)
                        .is_some_and(|b| b != AIR);
                    let Some(id) = id.filter(|_| !taken) else {
                        skipped += 1;
                        continue;
                    };
                    if let Some(s) = paid {
                        let Some(item) = self.bindings.item_of(id) else {
                            skipped += 1;
                            continue;
                        };
                        let have = left.entry(item).or_insert_with(|| s.inv.inv.count(item));
                        if *have == 0 {
                            *missing.entry(s.items.get(item).name.clone()).or_default() += 1;
                            continue;
                        }
                        *have -= 1;
                    }
                    queued += 1;
                    jobs.push(Job::Place {
                        pos,
                        block: name.to_owned(),
                    });
                    let config = bp.index([x, y, z]).map(|i| i as u32);
                    if let Some(text) = config.and_then(|i| bp.configs.get(&i)) {
                        jobs.push(setup(pos, text.lines().map(str::to_owned).collect()));
                    }
                }
            }
        }
        if let Some(all) = self.jobs() {
            all.extend(jobs);
        }
        (queued, skipped, missing)
    }

    /// 给框里每台可能的机器排一条套设置。返回排了几台。
    pub(crate) fn queue_remote_setup(&mut self, a: BlockPos, b: BlockPos, lines: &[String]) -> u32 {
        let area = Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z]);
        let mut jobs = Vec::new();
        for x in area.min[0]..=area.max[0] {
            for y in area.min[1]..=area.max[1] {
                for z in area.min[2]..=area.max[2] {
                    let pos = BlockPos::new(x, y, z);
                    if self.may_be_machine(pos) {
                        jobs.push(Job::Setup {
                            pos,
                            lines: lines.to_vec(),
                            wait_ms: 0,
                            tries: 0,
                        });
                    }
                }
            }
        }
        let count = jobs.len() as u32;
        if let Some(all) = self.jobs() {
            all.extend(jobs);
        }
        count
    }

    /// 每帧做一批够得着的活儿。
    pub(crate) fn run_remote_jobs(&mut self, ms: u32) {
        let Some(jobs) = self.jobs().map(std::mem::take) else {
            return;
        };
        let body = self.player.body.aabb(&self.player.cfg);
        let feet = self.player.body.pos.to_array();
        let mut eye = feet;
        eye[1] += f64::from(self.player.body.eye_height);
        let mut keep = Vec::new();
        let mut blocked = std::collections::HashSet::new();
        let mut places = 0;
        for mut job in jobs {
            let pos = job.pos();
            // 同一格前面的活儿没做完，后面的等着。
            if blocked.contains(&pos) {
                keep.push(job);
                continue;
            }
            let at = [pos.x, pos.y, pos.z];
            match &mut job {
                Job::Place { block, .. } => {
                    let reach = mw_actions::reach::block_reach();
                    let near =
                        mw_actions::reach::check_reach(eye.map(|v| v as f32), at, reach).is_ok();
                    let world = self.dim.streamer.world().block(pos);
                    if world.is_some_and(|b| b != AIR) {
                        continue;
                    }
                    let id = self.registry.lookup(block);
                    let inside = id.is_some_and(|id| self.registry.is_solid(id))
                        && body.overlaps_cell(glam::IVec3::from_array(at));
                    let sent = near
                        && !inside
                        && places < PLACES_PER_FRAME
                        && id.is_some_and(|id| self.predict_remote_edit(pos, id));
                    if sent {
                        places += 1;
                        continue;
                    }
                }
                Job::Setup { wait_ms, .. } if *wait_ms > 0 => {
                    *wait_ms = wait_ms.saturating_sub(ms);
                }
                Job::Setup { lines, tries, .. } => {
                    let ask = super::quick::Ask::Setup {
                        lines: lines.clone(),
                        tries: *tries,
                    };
                    if self.in_sight(feet.map(|v| v as f32), at) && self.ask_machine(pos, ask) {
                        continue;
                    }
                }
                Job::Read { index, .. } => {
                    let ask = super::quick::Ask::Read { index: *index };
                    if self.ask_machine(pos, ask) {
                        continue;
                    }
                }
            }
            blocked.insert(pos);
            keep.push(job);
        }
        if let Some(all) = self.jobs() {
            keep.append(all);
            *all = keep;
        }
    }
}

mod ask;

#[cfg(test)]
mod tests;
