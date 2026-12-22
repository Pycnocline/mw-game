//! 跟踪全部厂房终端：喂世界事件、按游戏时间推进、查询与撤销。

use std::collections::BTreeMap;

use mw_enclosure::{Limits, RoomId, Rooms, Verdict};
use mw_plant_hall::{depths, inner_minimum};
use mw_plant_line::{Stock, TICK_MS};
use mw_world::{BlockAccess, BlockPos, WorldEvent, AIR, CHUNK_SIZE};

use crate::catalog::{Catalog, Part};
use crate::hall::Hall;
use crate::save::Saved;
use crate::survey::near;
use crate::view::{HallIo, HallView};

/// 每刻用于成形重检的格数预算，清点另有同样一份（暂定：每游戏秒 40 万格）。
pub const CELLS_PER_TICK: u64 = 20_000;
/// 内部不超过这么多格的厂房，随世界事件当场清点完。
const SMALL: u64 = 4_096;

/// 外形还在检测，或厂内还没清点完。
pub(crate) fn checking(rooms: &Rooms, hall: &Hall) -> bool {
    hall.survey.is_some() || rooms.get(hall.room).is_some_and(|r| r.checking())
}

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
        let formed = hall.formed.is_some();
        self.halls.insert(pos, hall);
        if formed {
            self.rank();
        }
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
                                gone.push((pos, hall.dismantle(&self.catalog)));
                            }
                        }
                    }
                    self.changed(pos, old, new);
                    self.observe(world, pos);
                }
                WorldEvent::ChunkLoaded(c) => {
                    let o = c.origin();
                    let mut parts = Vec::new();
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let pos = o.offset([x, y, z]);
                                self.observe(world, pos);
                                let part = world.block(pos).and_then(|b| self.catalog.part(b));
                                parts.extend(part.map(|_| pos));
                            }
                        }
                    }
                    for hall in self.halls.values_mut() {
                        hall.returned(c, &parts);
                    }
                }
                _ => {}
            }
        }
        self.rooms.revisit(world);
        // 小厂房当场清点完；大的只登记，留给每刻的份额，免得一次卡住。
        for hall in self.halls.values_mut() {
            let cells = hall.formed.as_ref().map_or(0, |f| f.interior.cells());
            let now = if cells <= SMALL { u64::MAX } else { 0 };
            hall.refresh(world, &self.catalog, now);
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
            if relevant && self.rooms.get(hall.room).is_some_and(|r| r.holds(pos)) {
                hall.edits.insert(pos, catalog.part(new));
            }
            hall.floor_changed(pos, new != AIR);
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
            if relevant && near(&formed.interior, pos) {
                hall.dirty = true;
            }
        }
    }

    /// 按游戏时间推进 `ms` 毫秒的洁净度与生产。`power` 给出每个终端本段实得电力。
    pub fn run(&mut self, ms: u64, power: impl Fn(BlockPos) -> u64, io: &mut dyn HallIo) {
        self.remainder_ms += ms;
        while self.remainder_ms >= TICK_MS {
            self.remainder_ms -= TICK_MS;
            for (&pos, hall) in &mut self.halls {
                let checking = checking(&self.rooms, hall);
                hall.tick(&self.catalog, checking, power(pos), io);
            }
        }
    }

    /// 推进一刻份额的成形重检，并重新汇总变过的厂房。
    pub fn recheck<W: BlockAccess + ?Sized>(&mut self, world: &W) {
        let catalog = &self.catalog;
        let done = self.rooms.step(world, |b| catalog.shell(b), CELLS_PER_TICK);
        if !done.is_empty() {
            self.judge(&done);
        }
        let mut left = CELLS_PER_TICK;
        for hall in self.halls.values_mut() {
            left = left.saturating_sub(hall.refresh(world, &self.catalog, left));
        }
    }

    /// 按检测结论更新各厂房的形状。
    fn judge(&mut self, done: &[RoomId]) {
        for hall in self.halls.values_mut() {
            if !done.contains(&hall.room) {
                continue;
            }
            match self.rooms.get(hall.room).and_then(|r| r.verdict()) {
                Some(Verdict::Formed(formed)) => {
                    hall.formed = Some(formed.clone());
                    hall.aisles.forget();
                    hall.gaps.clear();
                    hall.stale = true;
                }
                // 还没成形过，又有区块没载入：等它回来再判。
                Some(Verdict::Unloaded(_)) => {}
                Some(Verdict::Leaking(gaps)) => hall.breach(gaps.clone()),
                _ => hall.breach(Vec::new()),
            }
        }
        self.rank();
    }

    /// 装配时给定的对照表。
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// 全部实物出入口。
    pub fn item_ports(&self) -> impl Iterator<Item = (BlockPos, crate::PortKind)> + '_ {
        self.ports_by_hall().map(|(pos, kind, _)| (pos, kind))
    }

    /// 全部实物出入口，连同所在厂房的种类。
    pub(crate) fn ports_by_hall(
        &self,
    ) -> impl Iterator<Item = (BlockPos, crate::PortKind, usize)> + '_ {
        let halls = self.halls.values();
        let ports = halls.flat_map(|h| h.ports.iter().map(|(&p, &k)| (p, k, h.kind)));
        ports.filter(|&(_, k, _)| k != crate::PortKind::Power)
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
        let halls = &self.catalog.halls;
        let own = |kind: usize| halls.get(kind).map_or(0, |h| h.min_cleanliness);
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
                hall.dirty |= hall.depth != depth;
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

    /// `pos` 在哪间成形的厂房里：返回最里层那间的终端。外壳本身不算厂内。
    pub fn hall_at(&self, pos: BlockPos) -> Option<BlockPos> {
        let inside = self.halls.iter().filter(|(_, h)| {
            let formed = h.formed.as_ref();
            formed.is_some_and(|f| f.interior.contains(pos))
        });
        inside.max_by_key(|(_, h)| h.depth).map(|(&p, _)| p)
    }

    /// 只读状态。
    pub fn view(&self, terminal: BlockPos) -> Option<HallView> {
        let hall = self.halls.get(&terminal)?;
        let groups = || hall.line.groups().map(|(_, g)| g);
        let checking = checking(&self.rooms, hall);
        Some(HallView {
            terminal,
            checking,
            stall: hall.stall(checking),
            open_doors: hall.open_doors.len(),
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
