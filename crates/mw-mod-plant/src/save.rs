//! 存档：按终端位置记内部游程、门、边界摘要、洁净度与生产状态。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::{digest, Formed, Interior, Run};
use mw_plant_hall::Air;
use mw_plant_line::Res;
use mw_world::{BlockAccess, BlockPos};

use crate::aisle::MAX_STOPS;
use crate::crew::Crew;
use crate::hall::Hall;
use crate::haul::{Haul, Trip};
use crate::site::PlantSite;

const VERSION: u8 = 5;

/// 读回、等终端出现的厂房。
#[derive(Clone)]
pub(crate) struct Saved {
    air: u64,
    formed: Option<(Vec<Run>, Vec<BlockPos>, u64)>,
    line: Vec<u8>,
    haul: Haul,
    crew: Crew,
    off: BTreeSet<BlockPos>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn pos(&mut self) -> Option<BlockPos> {
        Some(BlockPos::new(self.i32()?, self.i32()?, self.i32()?))
    }

    fn saved(&mut self) -> Option<Saved> {
        let air = self.u64()?;
        let formed = match self.take()? {
            [0] => None,
            [1] => {
                let mut runs = Vec::new();
                for _ in 0..self.u32()? {
                    let (x, z) = (self.i32()?, self.i32()?);
                    let (lo, hi) = (self.i32()?, self.i32()?);
                    if lo > hi {
                        return None;
                    }
                    runs.push(Run { x, z, lo, hi });
                }
                let mut doors = Vec::new();
                for _ in 0..self.u32()? {
                    doors.push(self.pos()?);
                }
                Some((runs, doors, self.u64()?))
            }
            _ => return None,
        };
        let len = self.u32()? as usize;
        let (line, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        let line = line.to_vec();
        Some(Saved {
            air,
            formed,
            line,
            haul: self.haul()?,
            crew: Crew::from_byte(self.take::<1>()?[0])?,
            off: (0..self.u32()?)
                .map(|_| self.pos())
                .collect::<Option<_>>()?,
        })
    }

    fn haul(&mut self) -> Option<Haul> {
        let mut out = Haul {
            clock: self.u64()?,
            sent: self.u64()?,
            ..Haul::default()
        };
        for _ in 0..self.u32()? {
            // 只有固体货上车。
            let (item, n) = (self.u32()?, self.u64()?);
            let (from, to) = (self.pos()?, self.pos()?);
            let (total_ms, left_ms) = (self.u64()?, self.u64()?);
            let [outbound] = self.take()?;
            let [stops] = self.take()?;
            let route = (0..stops).map(|_| self.pos()).collect::<Option<Vec<_>>>()?;
            let fits = route.len() <= MAX_STOPS;
            if n == 0 || left_ms > total_ms || outbound > 1 || !fits {
                return None;
            }
            out.trips.push(Trip {
                res: Res::Item(item),
                n,
                from,
                to,
                total_ms,
                left_ms,
                outbound: outbound == 1,
                route,
            });
        }
        Some(out)
    }
}

fn put_pos(out: &mut Vec<u8>, p: BlockPos) {
    for v in [p.x, p.y, p.z] {
        out.extend(v.to_le_bytes());
    }
}

fn put(out: &mut Vec<u8>, pos: BlockPos, saved: &Saved) {
    put_pos(out, pos);
    out.extend(saved.air.to_le_bytes());
    match &saved.formed {
        None => out.push(0),
        Some((runs, doors, digest)) => {
            out.push(1);
            out.extend((runs.len() as u32).to_le_bytes());
            for r in runs {
                for v in [r.x, r.z, r.lo, r.hi] {
                    out.extend(v.to_le_bytes());
                }
            }
            out.extend((doors.len() as u32).to_le_bytes());
            for &d in doors {
                put_pos(out, d);
            }
            out.extend(digest.to_le_bytes());
        }
    }
    out.extend((saved.line.len() as u32).to_le_bytes());
    out.extend(&saved.line);
    let haul = &saved.haul;
    let carts = haul.trips.iter().filter_map(|t| match t.res {
        Res::Item(item) => Some((item, t)),
        Res::Fluid(_) => None,
    });
    let carts: Vec<_> = carts.collect();
    out.extend(haul.clock.to_le_bytes());
    out.extend(haul.sent.to_le_bytes());
    out.extend((carts.len() as u32).to_le_bytes());
    for (item, t) in carts {
        out.extend(item.to_le_bytes());
        out.extend(t.n.to_le_bytes());
        put_pos(out, t.from);
        put_pos(out, t.to);
        out.extend(t.total_ms.to_le_bytes());
        out.extend(t.left_ms.to_le_bytes());
        out.push(u8::from(t.outbound));
        // 路线不超过 [`MAX_STOPS`] 个点，一个字节够记。
        out.push(t.route.len() as u8);
        for &p in &t.route {
            put_pos(out, p);
        }
    }
    out.push(saved.crew.to_byte());
    out.extend((saved.off.len() as u32).to_le_bytes());
    for &p in &saved.off {
        put_pos(out, p);
    }
}

impl Hall {
    /// `checking` 时改动还没检完，内部不可信，不存；读回后等区块到齐重检。
    fn saved(&self, checking: bool) -> Saved {
        Saved {
            air: self.air.units(),
            formed: self.formed.as_ref().filter(|_| !checking).map(|f| {
                let runs = f.interior.runs().collect();
                (runs, f.doors.clone(), f.digest)
            }),
            line: self.saved_line.clone().unwrap_or_else(|| self.line.save()),
            haul: self.haul.clone(),
            crew: self.crew,
            off: self.off.clone(),
        }
    }
}

impl PlantSite {
    /// 全部厂房的存档字节，含还没等到终端出现的。
    pub fn save(&self) -> Vec<u8> {
        let mut all = self.pending.clone();
        let checking = |h: &Hall| self.rooms.get(h.room).is_some_and(|r| r.checking());
        all.extend(self.halls.iter().map(|(&p, h)| (p, h.saved(checking(h)))));
        let mut out = vec![VERSION];
        out.extend((all.len() as u32).to_le_bytes());
        for (pos, saved) in &all {
            put(&mut out, *pos, saved);
        }
        out
    }

    /// 读回 [`PlantSite::save`] 的字节，须在喂入世界事件之前。坏存档整体拒绝。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let read = || {
            let mut r = Reader(bytes);
            if r.take()? != [VERSION] {
                return None;
            }
            let mut pending = BTreeMap::new();
            for _ in 0..r.u32()? {
                let pos = r.pos()?;
                pending.insert(pos, r.saved()?);
            }
            r.0.is_empty().then_some(pending)
        };
        self.pending = read().ok_or("厂房存档无效")?;
        Ok(())
    }

    /// 为新出现的终端建立厂房。存档摘要与世界相符时直接沿用内部，否则重检，没载入的部分按存档算。
    pub(crate) fn adopt<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        pos: BlockPos,
        kind: usize,
    ) -> Hall {
        let Some(saved) = self.pending.remove(&pos) else {
            return Hall::new(kind, self.rooms.add(pos));
        };
        let catalog = &self.catalog;
        let last = saved.formed.map(|(runs, doors, digest)| Formed {
            interior: Interior::from_runs(runs),
            doors,
            digest,
        });
        let whole = |f: &Formed| digest(world, &f.interior, |b| catalog.shell(b)) == Some(f.digest);
        let (room, formed) = match last {
            Some(f) if whole(&f) => (self.rooms.restore(pos, f.clone()), Some(f)),
            Some(f) => (self.rooms.recall(pos, f), None),
            None => (self.rooms.add(pos), None),
        };
        let mut hall = Hall::new(kind, room);
        hall.air = Air::from_units(saved.air);
        hall.saved_line = Some(saved.line);
        hall.haul = saved.haul;
        hall.crew = saved.crew;
        hall.off = saved.off;
        hall.formed = formed;
        hall.stale = hall.formed.is_some();
        hall
    }
}
