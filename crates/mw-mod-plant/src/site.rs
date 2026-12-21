//! 跟踪全部厂房终端：喂世界事件、按游戏时间推进、查询与撤销。

use std::collections::BTreeMap;

use mw_enclosure::{Limits, Rooms, Verdict};
use mw_plant_hall::{depths, inner_minimum};
use mw_plant_line::{Stock, TICK_MS};
use mw_world::{BlockAccess, BlockPos, WorldEvent, CHUNK_SIZE};

use crate::catalog::{Catalog, Part};
use crate::hall::{Hall, HallIo, HallView};
use crate::save::Saved;

/// 每刻用于成形重检的格数预算（暂定：每游戏秒 40 万格）。
pub const CELLS_PER_TICK: u64 = 20_000;

/// 全部厂房。
pub struct PlantSite {
    pub(crate) catalog: Catalog,
    pub(crate) rooms: Rooms,
    pub(crate) halls: BTreeMap<BlockPos, Hall>,
    pub(crate) pending: BTreeMap<BlockPos, Saved>,
    remainder_ms: u64,
}

impl PlantSite {
    /// 以宿主装配的对照表建立。
    pub fn new(catalog: Catalog) -> Self {
        Self {
            catalog,
            rooms: Rooms::new(Limits::default()),
            halls: BTreeMap::new(),
            pending: BTreeMap::new(),
            remainder_ms: 0,
        }
    }

    fn observe<W: BlockAccess + ?Sized>(&mut self, world: &W, pos: BlockPos) {
        let part = world.block(pos).and_then(|b| self.catalog.part(b));
        let Some(Part::Terminal(kind)) = part else {
            return;
        };
        if self.halls.contains_key(&pos) {
            return;
        }
        let hall = self.adopt(world, pos, kind);
        self.halls.insert(pos, hall);
    }

    /// 处理世界事件。返回被拆掉的终端连同厂内实物。
    pub fn on_events<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        events: &[WorldEvent],
    ) -> Vec<(BlockPos, Stock)> {
        let mut gone = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if let Some(hall) = self.halls.get(&pos) {
                        if self.catalog.part(new) != Some(Part::Terminal(hall.kind)) {
                            if let Some(hall) = self.halls.remove(&pos) {
                                self.rooms.remove(hall.room);
                                gone.push((pos, hall.line.dismantle()));
                            }
                        }
                    }
                    self.changed(pos, old, new);
                    self.observe(world, pos);
                }
                WorldEvent::ChunkLoaded(c) => {
                    let o = c.origin();
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                self.observe(world, o.offset([x, y, z]));
                            }
                        }
                    }
                    for hall in self.halls.values() {
                        let room = self.rooms.get(hall.room);
                        if matches!(room.and_then(|r| r.verdict()), Some(Verdict::Unloaded(_))) {
                            self.rooms.mark(hall.room);
                        }
                    }
                }
                _ => {}
            }
        }
        for hall in self.halls.values_mut().filter(|h| h.stale) {
            hall.survey(world, &self.catalog);
        }
        gone
    }

    fn changed(&mut self, pos: BlockPos, old: mw_world::BlockId, new: mw_world::BlockId) {
        let catalog = &self.catalog;
        self.rooms
            .block_changed(pos, old, new, |b| catalog.shell(b));
        let opened = catalog.part(new) == Some(Part::Door { open: true });
        let relevant = catalog.part(old).is_some() || catalog.part(new).is_some();
        for hall in self.halls.values_mut() {
            let Some(formed) = &hall.formed else {
                continue;
            };
            if formed.doors.binary_search(&pos).is_ok() {
                if opened {
                    hall.open_doors.insert(pos);
                    hall.air.open_door();
                } else {
                    hall.open_doors.remove(&pos);
                }
            }
            let near = [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ]
            .iter()
            .any(|&d| formed.interior.contains(pos.offset(d)));
            if relevant && (near || formed.interior.contains(pos)) {
                hall.stale = true;
            }
        }
    }

    /// 按游戏时间推进 `ms` 毫秒的洁净度与生产。`power` 给出每个终端本段实得电力。
    pub fn run(&mut self, ms: u64, power: impl Fn(BlockPos) -> u64, io: &mut dyn HallIo) {
        self.remainder_ms += ms;
        while self.remainder_ms >= TICK_MS {
            self.remainder_ms -= TICK_MS;
            for (&pos, hall) in &mut self.halls {
                let checking = self.rooms.get(hall.room).is_some_and(|r| r.checking());
                hall.tick(&self.catalog, checking, power(pos), io);
            }
        }
    }

    /// 推进一刻份额的成形重检，并重新汇总变过的厂房。
    pub fn recheck<W: BlockAccess + ?Sized>(&mut self, world: &W) {
        let catalog = &self.catalog;
        let done = self.rooms.step(world, |b| catalog.shell(b), CELLS_PER_TICK);
        if done.is_empty() {
            return;
        }
        for hall in self.halls.values_mut() {
            if !done.contains(&hall.room) {
                continue;
            }
            match self.rooms.get(hall.room).and_then(|r| r.verdict()) {
                Some(Verdict::Formed(formed)) => {
                    hall.formed = Some(formed.clone());
                    hall.gaps.clear();
                    hall.stale = true;
                }
                other => {
                    hall.gaps = match other {
                        Some(Verdict::Leaking(gaps)) => gaps.clone(),
                        _ => Vec::new(),
                    };
                    hall.formed = None;
                    hall.air.breach();
                }
            }
        }
        self.rank();
        for hall in self.halls.values_mut().filter(|h| h.stale) {
            hall.survey(world, &self.catalog);
        }
    }

    /// 装配时给定的对照表。
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// 全部实物出入口。
    pub fn item_ports(&self) -> impl Iterator<Item = (BlockPos, crate::PortKind)> + '_ {
        let ports = self.halls.values().flat_map(|h| h.ports.iter());
        ports
            .filter(|(_, &k)| k != crate::PortKind::Power)
            .map(|(&p, &k)| (p, k))
    }

    /// 重算嵌套层数与各层开工洁净度。
    pub(crate) fn rank(&mut self) {
        let formed: Vec<_> = self
            .halls
            .iter()
            .filter_map(|(&p, h)| Some((p, h.kind, &h.formed.as_ref()?.interior)))
            .collect();
        let rooms: Vec<_> = formed.iter().map(|f| f.2).collect();
        let layers = depths(&rooms);
        let own = |kind: usize| {
            self.catalog
                .halls
                .get(kind)
                .map_or(0, |h| h.min_cleanliness)
        };
        let mut order: Vec<usize> = (0..formed.len()).collect();
        order.sort_by_key(|&i| layers[i]);
        let mut ranked = Vec::new();
        for i in order {
            let outer: Vec<u8> = ranked
                .iter()
                .filter(|&&(j, _)| mw_plant_hall::depths(&[rooms[i], rooms[j]])[0] == 2)
                .map(|&(_, need)| need)
                .collect();
            ranked.push((i, inner_minimum(own(formed[i].1), &outer)));
        }
        let result: Vec<(BlockPos, usize, u8)> = ranked
            .into_iter()
            .map(|(i, need)| (formed[i].0, layers[i], need))
            .collect();
        for (pos, depth, required) in result {
            if let Some(hall) = self.halls.get_mut(&pos) {
                hall.stale |= hall.depth != depth;
                hall.depth = depth;
                hall.required = required;
            }
        }
    }

    /// 某终端当前的满载用电。
    pub fn demand(&self, terminal: BlockPos) -> u64 {
        self.halls.get(&terminal).map_or(0, Hall::demand)
    }

    /// 全部终端位置。
    pub fn terminals(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.halls.keys().copied()
    }

    /// 某终端的能量口。
    pub fn power_ports(&self, terminal: BlockPos) -> Vec<BlockPos> {
        let ports = self.halls.get(&terminal).map(|h| h.ports.iter());
        ports
            .into_iter()
            .flatten()
            .filter(|(_, &k)| k == crate::PortKind::Power)
            .map(|(&p, _)| p)
            .collect()
    }

    /// 只读状态。
    pub fn view(&self, terminal: BlockPos) -> Option<HallView> {
        let hall = self.halls.get(&terminal)?;
        let groups = || hall.line.groups().map(|(_, g)| g);
        Some(HallView {
            terminal,
            checking: self.rooms.get(hall.room).is_some_and(|r| r.checking()),
            formed: hall.formed.is_some(),
            gaps: hall.gaps.clone(),
            missing: hall
                .assessment
                .as_ref()
                .map_or_else(Vec::new, |a| a.missing.clone()),
            cleanliness: hall.air.percent(),
            required: hall.required,
            depth: hall.depth,
            devices: groups().map(|g| g.devices()).sum(),
            busy: groups().map(|g| g.busy()).sum(),
            demand: hall.demand(),
        })
    }
}
