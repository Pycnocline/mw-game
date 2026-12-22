//! 单机粘贴：照着蓝图分帧放方块，大块不会卡住画面。
//!
//! 生存模式放一格扣一件；目标格不是空气就跳过。占好几格的整机只记主格，放的时候整台的格子都要空着。
//! 没放完的部分不存盘：按清除键、换维度或退出都会丢掉（已经放下的和扣掉的料保持一致）。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_gear::tools_blueprint_projection_later::Blueprint;
use mw_world::body::cells_of;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, LocalPos, AIR};
use std::collections::BTreeMap;

/// 一帧最多放的方块数。
const PLACES_PER_FRAME: u32 = 2048;
/// 一帧最多查看的格数（含蓝图里的空格）。
const SCANS_PER_FRAME: usize = 16_384;
/// 整份蓝图不超过这么多格时，放下的区块优先重建网格，立刻看得见。
const URGENT_CELLS: usize = 4096;

/// 粘贴结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PasteReport {
    /// 放下的格数。
    pub placed: u32,
    /// 目标格已有东西（含玩家站着的格）而跳过的格数。
    pub blocked: u32,
    /// 背包里不够的物品名与缺口。
    pub missing: BTreeMap<String, u32>,
    /// 没有对应物品或本局没有这种方块而放不了的格数。
    pub unsupported: u32,
}

/// 一份还没放完的粘贴。
pub(crate) struct PasteJob {
    bp: Blueprint,
    /// 蓝图方块表逐项认出的编号，本局没有的是 `None`。
    ids: Vec<Option<BlockId>>,
    origin: BlockPos,
    /// 下一个要看的格下标。
    next: usize,
    report: PasteReport,
}

impl PasteJob {
    pub(crate) fn new(bp: &Blueprint, origin: BlockPos, registry: &dyn BlockRegistry) -> Self {
        Self {
            ids: bp.palette.iter().map(|n| registry.lookup(n)).collect(),
            bp: bp.clone(),
            origin,
            next: 0,
            report: PasteReport::default(),
        }
    }

    fn done(&self) -> bool {
        self.next >= self.bp.cells.len()
    }

    /// 下标对应的目标位置；下标顺序是 x 最快、再 z、再 y，所以从下往上放。
    fn target(&self, index: usize) -> BlockPos {
        let [sx, _, sz] = self.bp.size.map(|n| n as usize);
        let at = [index % sx, index / sx / sz, index / sx % sz];
        self.origin.offset(at.map(|v| v as i32))
    }
}

impl VoxelGame {
    /// 以 `origin` 为最小角照着蓝图一次放完。`survival` 为 `None` 时不扣料。
    /// 机器与管件设置在方块被模拟认出后（之后几帧内）套上。
    pub fn blueprint_paste(
        &mut self,
        bp: &Blueprint,
        origin: BlockPos,
        mut survival: Option<&mut Survival<'_>>,
    ) -> PasteReport {
        let mut job = PasteJob::new(bp, origin, &*self.registry);
        while !job.done() {
            self.paste_batch(&mut job, survival.as_deref_mut());
        }
        job.report
    }

    /// 同 [`VoxelGame::blueprint_paste`]，但分到之后的各帧里放。上一份没放完返回 `false`。
    pub fn blueprint_paste_start(&mut self, bp: &Blueprint, origin: BlockPos) -> bool {
        if self.build.pasting.is_some() {
            return false;
        }
        self.build.pasting = Some(PasteJob::new(bp, origin, &*self.registry));
        true
    }

    /// 还有没放完的粘贴。
    pub fn pasting(&self) -> bool {
        self.build.pasting.is_some()
    }

    /// 每帧推进一批；放完时报结果。
    pub(super) fn step_paste(
        &mut self,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        let Some(mut job) = self.build.pasting.take() else {
            return;
        };
        self.paste_batch(&mut job, survival);
        if !job.done() {
            self.build.pasting = Some(job);
            return;
        }
        let report = job.report;
        let skipped = report.blocked + report.unsupported;
        notes.push(crate::i18n::tr_args(
            "play.build.pasted",
            &[
                ("placed", &report.placed.to_string()),
                ("skipped", &skipped.to_string()),
            ],
        ));
        super::missing_note(&report.missing, notes);
    }

    fn paste_batch(&mut self, job: &mut PasteJob, mut survival: Option<&mut Survival<'_>>) {
        let body = self.player.body.aabb(&self.player.cfg);
        let end = job.bp.cells.len().min(job.next + SCANS_PER_FRAME);
        let mut edits: BTreeMap<(i32, i32, i32), Vec<(LocalPos, BlockId)>> = BTreeMap::new();
        let mut placed = Vec::new();
        let mut count = 0;
        while job.next < end && count < PLACES_PER_FRAME {
            let index = job.next;
            job.next += 1;
            let Some(palette) = usize::from(job.bp.cells[index]).checked_sub(1) else {
                continue;
            };
            let Some(id) = job.ids[palette] else {
                job.report.unsupported += 1;
                continue;
            };
            let at = job.target(index);
            let free = |at: BlockPos| {
                self.dim.streamer.world().block(at) == Some(AIR)
                    && !(self.registry.is_solid(id)
                        && body.overlaps_cell(glam::IVec3::new(at.x, at.y, at.z)))
            };
            if !free(at) || !cells_of(&*self.registry, at, id).all(free) {
                job.report.blocked += 1;
                continue;
            }
            if !self.pay_for(id, survival.as_deref_mut(), &mut job.report) {
                continue;
            }
            let c = at.chunk();
            edits
                .entry((c.x, c.y, c.z))
                .or_default()
                .push((at.local(), id));
            count += 1;
            placed.push((at, index as u32));
        }
        let world = self.dim.streamer.world_mut();
        for ((x, y, z), cells) in edits {
            world.edit_chunk(ChunkPos::new(x, y, z), &cells, &*self.registry);
        }
        let urgent = job.bp.cells.len() <= URGENT_CELLS;
        for (at, index) in placed {
            job.report.placed += 1;
            self.drop_lock(at);
            if urgent {
                self.dim.streamer.mark_interactive(at);
            }
            if let Some(text) = job.bp.configs.get(&index) {
                let lines = text.lines().map(|l| (at, l.to_string(), 0));
                self.build.pending.extend(lines);
            }
        }
    }

    /// 扣下放一格 `id` 要用的物品；放不了或不够时记进报告并返回 `false`。
    fn pay_for(
        &self,
        id: BlockId,
        survival: Option<&mut Survival<'_>>,
        report: &mut PasteReport,
    ) -> bool {
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return true;
        };
        let Some(item) = self.bindings.item_of(id) else {
            report.unsupported += 1;
            return false;
        };
        if s.inv.inv.remove(item, 1) {
            return true;
        }
        let name = s.items.get(item).name.clone();
        *report.missing.entry(name).or_default() += 1;
        false
    }
}
