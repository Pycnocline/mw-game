//! 清点厂内的能力点、设备与出入口。
//!
//! 形状变过才从头清点，按格数分几刻做完；形状没变时只改动过的那几格，大厂房里放一台设备也不卡。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::{Interior, NEAR};
use mw_plant_hall::{evaluate, Capability, Census};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, AIR};

use crate::aisle::low;
use crate::catalog::{Catalog, Part};
use crate::hall::{Hall, PORT_RATE};
use crate::rig::Rigs;
use crate::view::PortKind;

/// 厂内各种部件，按坐标存。
#[derive(Default)]
struct Found {
    providers: BTreeMap<BlockPos, (Capability, u64)>,
    ports: BTreeMap<BlockPos, PortKind>,
    /// 设备和配套组件。
    pieces: BTreeMap<BlockPos, BlockId>,
}

impl Found {
    fn put(&mut self, pos: BlockPos, block: BlockId, catalog: &Catalog, produces: bool) {
        match catalog.part(block) {
            Some(Part::Provider {
                capability, amount, ..
            }) => {
                self.providers.insert(pos, (capability, amount));
            }
            Some(Part::Port(kind)) if produces => {
                self.ports.insert(pos, kind);
            }
            Some(Part::Device(_) | Part::Module(_)) => {
                self.pieces.insert(pos, block);
            }
            _ => {}
        }
    }

    fn clear(&mut self, pos: BlockPos) {
        self.providers.remove(&pos);
        self.ports.remove(&pos);
        self.pieces.remove(&pos);
    }
}

/// 这种厂房有没有自己的生产线；没有的不碰出入口。
fn produces(catalog: &Catalog, kind: usize) -> bool {
    catalog.halls.get(kind).is_some_and(|h| h.produces)
}

/// 该格是否在内部或紧贴内部。
pub(crate) fn near(interior: &Interior, pos: BlockPos) -> bool {
    interior.contains(pos) || NEAR.iter().any(|&d| interior.contains(pos.offset(d)))
}

/// 做到一半的清点。
pub(crate) struct Survey {
    census: Census,
    found: Found,
    /// 贴地两格里被方块占住的。
    blocked: BTreeSet<BlockPos>,
    /// 没载入的一格。
    away: Option<BlockPos>,
}

impl Hall {
    /// 内部的一格放了或拆了方块：贴地的话过道跟着变。
    pub fn floor_changed(&mut self, pos: BlockPos, full: bool) {
        let Some(formed) = &self.formed else {
            return;
        };
        if !low(&formed.interior, pos) {
            return;
        }
        self.aisles.set(pos, full);
        // 清点到一半：看过的格不会再看，这里补上。
        if let Some(survey) = &mut self.survey {
            match full {
                true => survey.blocked.insert(pos),
                false => survey.blocked.remove(&pos),
            };
        }
    }

    /// 区块 `chunk` 回来了，里面现有的部件在 `parts`：和上次记下的都重新核对一遍。
    pub fn returned(&mut self, chunk: ChunkPos, parts: &[BlockPos]) {
        let Some(formed) = self.formed.as_ref().filter(|_| self.assessment.is_some()) else {
            return;
        };
        let known = self.providers.keys().chain(self.ports.keys());
        let known = known.chain(self.pieces.keys()).copied();
        let known = known.filter(|p| p.chunk() == chunk);
        let now = parts.iter().copied().filter(|&p| near(&formed.interior, p));
        let all: Vec<_> = known.chain(now).collect();
        self.dirty |= !all.is_empty();
        for pos in all {
            // 真正的内容在更新时从世界里读。
            self.edits.entry(pos).or_insert(None);
        }
    }

    /// 推进清点，最多看约 `budget` 格，返回看了几格。没载入的格沿用上次的结果，在场的照实更新。
    pub fn refresh<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        catalog: &Catalog,
        budget: u64,
    ) -> u64 {
        let Some(formed) = &self.formed else {
            return 0;
        };
        // 还没汇总过就没有上次的结果可沿用，那一格回来之前不必从头再看。
        let first = self.assessment.is_none() || self.saved_line.is_some();
        let back = self.waiting.map(|p| world.block(p).is_some());
        if back == Some(true) || (self.stale && !(first && back == Some(false))) {
            self.stale = false;
            self.waiting = None;
            self.survey = Some(Survey {
                census: Census::new(&formed.interior),
                found: Found::default(),
                blocked: BTreeSet::new(),
                away: None,
            });
        }
        let Some(mut survey) = self.survey.take() else {
            // 从头清点还没做过时不能只补几格。
            if self.dirty && !first {
                let found = Found {
                    providers: std::mem::take(&mut self.providers),
                    ports: std::mem::take(&mut self.ports),
                    pieces: self.pieces.clone(),
                };
                self.settle(world, catalog, found);
            }
            return 0;
        };
        if budget == 0 {
            self.survey = Some(survey);
            return 0;
        }
        let produces = produces(catalog, self.kind);
        let Survey {
            census,
            found,
            blocked,
            away,
        } = &mut survey;
        let spent = census.step(&formed.interior, budget, |pos| {
            let here = world.block(pos);
            let full = here.map_or_else(|| self.aisles.holds(pos), |b| b != AIR);
            if full && low(&formed.interior, pos) {
                blocked.insert(pos);
            }
            if let Some(block) = here {
                return found.put(pos, block, catalog, produces);
            }
            // 少看一格就会把那边的设备当成拆掉，丢掉在制批次。
            *away = Some(pos);
            let kept = self.providers.get(&pos).copied();
            found.providers.extend(kept.map(|k| (pos, k)));
            found.ports.extend(self.ports.get(&pos).map(|&k| (pos, k)));
            let piece = self.pieces.get(&pos).copied();
            found.pieces.extend(piece.map(|b| (pos, b)));
        });
        if !census.done() {
            self.survey = Some(survey);
            return spent;
        }
        self.waiting = *away;
        if first && away.is_some() {
            self.stale = true;
            return spent;
        }
        let open = |p: &BlockPos| {
            let edited = || self.edits.get(p).copied();
            match world.block(*p).map(Some).or_else(edited) {
                Some(block) => {
                    block.and_then(|b| catalog.part(b)) == Some(Part::Door { open: true })
                }
                None => self.open_doors.contains(p),
            }
        };
        self.open_doors = formed.doors.iter().copied().filter(open).collect();
        self.aisles.reset(survey.blocked);
        self.settle(world, catalog, survey.found);
        spent
    }

    /// 把动过的格补进 `found`，再按它更新条件、设备和出入口。
    fn settle<W: BlockAccess + ?Sized>(&mut self, world: &W, catalog: &Catalog, mut found: Found) {
        let Some(formed) = &self.formed else {
            return;
        };
        for (pos, edited) in std::mem::take(&mut self.edits) {
            found.clear(pos);
            if near(&formed.interior, pos) {
                if let Some(block) = world.block(pos).or(edited) {
                    found.put(pos, block, catalog, produces(catalog, self.kind));
                }
            }
        }
        self.dirty = false;
        if let Some(hall) = catalog.halls.get(self.kind) {
            let points = found.providers.values().copied().collect();
            self.assessment = Some(evaluate(hall, &formed.interior, &points, self.depth));
        }
        self.providers = found.providers;
        let owner = self.yields_to.is_none();
        let ours = |b: &BlockId| match catalog.part(*b) {
            Some(Part::Device(i)) => catalog.devices.get(i).is_some_and(|d| d.hall == self.kind),
            Some(Part::Module(_)) => true,
            _ => false,
        };
        found.pieces.retain(|_, b| owner && ours(b));
        if owner {
            // 拆掉的控制柜重新放下时是开着的。
            self.off.retain(|p| found.pieces.contains_key(p));
        }
        self.rigs = Rigs::assemble(catalog, &found.pieces, &self.off);
        self.pieces = found.pieces;
        self.sync_devices(catalog, self.rigs.ready());
        if !owner {
            found.ports.clear();
        }
        let count = |k| found.ports.values().filter(|&&v| v == k).count() as u64;
        self.line.intake.per_second = count(PortKind::In) * PORT_RATE;
        self.line.output.per_second = count(PortKind::Out) * PORT_RATE;
        self.ports = found.ports;
        self.restore_line(catalog);
    }
}
