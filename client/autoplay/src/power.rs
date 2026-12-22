//! 给机器接电：挑摆得开的地方，接电缆和发电机，添燃料。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_world::BlockPos;

/// 一次最多给发电机添几件燃料。
const FUEL: u32 = 24;

/// 水平四邻。
pub(crate) const FLAT: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

impl Bot {
    /// 一台有动力的机器；没有就新摆，动力也一起配上。
    pub(crate) fn powered(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
        if self.windy(station) {
            return self.blown(station, depth);
        }
        let at = match self.placed(station) {
            Some(at) => at,
            None => {
                self.obtain(station, 1, depth + 1)?;
                self.keep(station, 1);
                let spot = self.wired_spot(depth);
                self.release(station, 1);
                match spot? {
                    Some(p) => {
                        self.reach_to_place(p)?;
                        self.place_at(station, p)?;
                        p
                    }
                    None => self.set_with_room(station)?,
                }
            }
        };
        let (cables, engines) = self.grid(at);
        if cables.is_empty() {
            self.wire_up(at, depth)?;
        } else if engines.is_empty() {
            self.add_engine(&cables, depth)?;
        }
        self.stoke(at, depth)?;
        Ok(at)
    }

    /// 由风机带动的机器。
    fn blown(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
        if let Some(at) = self.placed(station) {
            self.face(at)?;
            if self.has_wind(at) || !self.grid(at).1.is_empty() {
                return Ok(at);
            }
            if FLAT.iter().any(|d| self.takes_wind(at.offset(*d), at)) {
                self.add_wind(at, depth)?;
                return Ok(at);
            }
            self.uproot(at, station)?;
        }
        self.obtain(station, 1, depth + 1)?;
        self.keep(station, 1);
        let at = self.set_in_wind(station, depth);
        self.release(station, 1);
        at
    }

    /// 备好风机，到露天处把机器和风机一起摆下；这处摆不成就拆了换一处。
    fn set_in_wind(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
        let mut why = String::new();
        for _ in 0..3 {
            self.obtain("wind_hub", 1, depth + 1)?;
            self.seek_yard()?;
            let at = self.set_with_room(station)?;
            match self.add_wind(at, depth) {
                Ok(()) => return Ok(at),
                Err(e) => why = e,
            }
            self.uproot(at, station)?;
            let from = self.feet();
            self.go(from + glam::Vec3::X * 12.0, &move |_, p| {
                mid(p).distance(from) > 8.0
            })?;
        }
        Err(why)
    }

    /// 摆第一台机器：挑一处旁边还放得下电缆和发电机的平地，没有就平整出一条三格的来。
    fn set_with_room(&mut self, station: &str) -> Result<BlockPos, Stuck> {
        let windy = self.windy(station);
        for tidy_up in [false, true] {
            let me = self.cell();
            let near = (-5i32..=5).flat_map(|x| (-5i32..=5).map(move |z| (x * x + z * z, x, z)));
            let mut near: Vec<_> = near.filter(|n| n.0 > 2).collect();
            near.sort_unstable();
            for (_, x, z) in near {
                for (y, d) in [0, 1, -1].into_iter().flat_map(|y| FLAT.map(|d| (y, d))) {
                    let at = me.offset([x, y, z]);
                    let row = [at, at.offset(d), at.offset(d).offset(d)];
                    let floor = row.iter().all(|p| self.is_solid(p.offset([0, -1, 0])));
                    let ours = |p: &BlockPos| self.mine.contains(&[p.x, p.y, p.z]);
                    let wet = row.iter().any(|p| self.wet(*p));
                    if !floor || wet || row.iter().any(ours) || row.contains(&me) || self.shades(at)
                    {
                        continue;
                    }
                    if windy && !(self.open_sky(at) && self.takes_wind(row[1], at)) {
                        continue;
                    }
                    if !tidy_up && !row.iter().all(|p| self.stands(*p)) {
                        continue;
                    }
                    if self.level(&row).is_ok()
                        && self.reach_to_place(at).is_ok()
                        && self.place_at(station, at).is_ok()
                    {
                        return Ok(at);
                    }
                }
            }
        }
        self.set_near(station)
    }

    /// 把一排格子和它们头顶挖空。
    pub(crate) fn level(&mut self, row: &[BlockPos]) -> Result<(), Stuck> {
        for p in row.iter().flat_map(|p| [p.offset([0, 1, 0]), *p]) {
            if self.is_solid(p) {
                self.reach(p)?;
                self.break_cell(p)?;
            }
        }
        Ok(())
    }

    /// 顺着电缆摸一遍，返回这台机器连着的电缆和发电机。
    fn grid(&self, at: BlockPos) -> (Vec<BlockPos>, Vec<BlockPos>) {
        let (mut cables, mut engines) = (Vec::<BlockPos>::new(), Vec::new());
        let mut next = vec![at];
        while let Some(p) = next.pop() {
            for q in FLAT.iter().map(|d| p.offset(*d)) {
                if self.name(q).ends_with(":cable") && !cables.contains(&q) {
                    cables.push(q);
                    next.push(q);
                } else if p != at && self.name(q).ends_with(":generator") && !engines.contains(&q) {
                    engines.push(q);
                }
            }
        }
        (cables, engines)
    }

    /// 有电缆没发电机：在电缆边上补一台。
    fn add_engine(&mut self, cables: &[BlockPos], depth: u32) -> Result<(), Stuck> {
        self.obtain("generator", 1, depth + 1)?;
        let spots = cables.iter().flat_map(|c| FLAT.map(|d| c.offset(d)));
        for p in spots.collect::<Vec<_>>() {
            if self.stands(p)
                && self.reach_to_place(p).is_ok()
                && self.place_at("generator", p).is_ok()
            {
                return Ok(());
            }
        }
        Err("电缆边上没地方摆发电机".into())
    }

    /// 电缆旁边还能摆机器的空格；电缆周围满了就再接一节。
    fn wired_spot(&mut self, depth: u32) -> Result<Option<BlockPos>, Stuck> {
        for _ in 0..4 {
            let Some(cable) = self.placed("cable") else {
                return Ok(None);
            };
            let near: Vec<BlockPos> = self
                .mine
                .iter()
                .map(|p| BlockPos::new(p[0], p[1], p[2]))
                .filter(|p| {
                    self.name(*p).ends_with(":cable") && mid(*p).distance(mid(cable)) < 12.0
                })
                .collect();
            let free: Vec<BlockPos> = near
                .iter()
                .flat_map(|c| FLAT.iter().map(move |d| c.offset(*d)))
                .filter(|p| self.stands(*p))
                .collect();
            // 留一格给下一节电缆。
            if free.len() > 1 {
                return Ok(free.first().copied());
            }
            let Some(p) = free.first().copied() else {
                return Ok(None);
            };
            self.obtain("cable", 1, depth + 1)?;
            self.reach_to_place(p)?;
            self.place_at("cable", p)?;
        }
        Ok(None)
    }

    /// 空的、能站住一台机器。
    pub(crate) fn stands(&self, p: BlockPos) -> bool {
        !self.is_solid(p)
            && self.is_solid(p.offset([0, -1, 0]))
            && !self.is_solid(p.offset([0, 1, 0]))
            && !self.wet(p)
    }

    /// 在机器旁边接一节电缆和一台发电机。
    fn wire_up(&mut self, at: BlockPos, depth: u32) -> Result<(), Stuck> {
        self.obtain("cable", 1, depth + 1)?;
        self.keep("cable", 1);
        let got = self.obtain("generator", 1, depth + 1);
        self.release("cable", 1);
        got?;
        self.face(at)?;
        for d in FLAT {
            let c = at.offset(d);
            let g = c.offset(d);
            if !(self.stands(c) && self.stands(g)) {
                continue;
            }
            self.reach_to_place(c)?;
            self.place_at("cable", c)?;
            self.reach_to_place(g)?;
            self.place_at("generator", g)?;
            return Ok(());
        }
        Err(format!("{} 旁边没地方接电", self.name(at)))
    }

    /// 走到摆得下 `at` 的地方：离得合适，而且看得见要贴的地面。
    pub(crate) fn reach_to_place(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.reach_to_place_but(at, &[])
    }

    /// 同 [`Bot::reach_to_place`]，但不站在 `not` 里的格子上。
    pub(crate) fn reach_to_place_but(
        &mut self,
        at: BlockPos,
        not: &[BlockPos],
    ) -> Result<(), Stuck> {
        let floor = at.offset([0, -1, 0]);
        let point = mid(at) - glam::Vec3::Y * 0.52;
        self.go(mid(at), &move |bot, p| {
            let eye = crate::gather::eye_at(p);
            let far = point.distance(eye);
            if !(1.6..4.2).contains(&far) || (p.x, p.z) == (at.x, at.z) || not.contains(&p) {
                return false;
            }
            let hit = bot.game.pick_far(eye, (point - eye) / far, 5.0);
            hit.is_some_and(|[x, y, z]| {
                let hit = BlockPos::new(x, y, z);
                hit == floor || !bot.is_solid(hit)
            })
        })
    }

    /// 发电机快没燃料就添一把。
    pub(crate) fn stoke(&mut self, machine: BlockPos, depth: u32) -> Result<(), Stuck> {
        self.face(machine)?;
        match self.grid(machine).1.first().copied() {
            Some(at) => self.refuel(at, depth),
            None => Ok(()),
        }
    }

    /// 给这台发电机添燃料。
    pub(crate) fn refuel(&mut self, at: BlockPos, depth: u32) -> Result<(), Stuck> {
        let Some(tank) = self.game.industry().and_then(|i| i.generator_fuel(at)) else {
            return Err("发电机不见了".into());
        };
        if tank.fuel * 3 > tank.cap {
            return Ok(());
        }
        let have = tank
            .fuel_keys
            .iter()
            .find(|k| self.free(k) >= FUEL / 2)
            .cloned();
        let key = match have {
            Some(k) => k,
            None => {
                let mut keys = tank.fuel_keys.clone();
                keys.sort_by(|a, b| self.book.cost(a).total_cmp(&self.book.cost(b)));
                let key = keys.first().ok_or("发电机没有能烧的")?.clone();
                self.obtain(&key, FUEL / 2, depth + 1)?;
                key
            }
        };
        let all = self.free(&key).clamp(1, FUEL);
        self.feed(at, &key, all).map(drop)
    }
}
