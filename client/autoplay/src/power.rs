//! 用机器：摆好、接上发电机、放料、等、取成品。全用右键，不开窗口；要指定配方时算点一下窗口。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::Way;
use crate::path::mid;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 加工时间按估计的几倍等，超过就算停工。
const PATIENCE: f64 = 6.0;
/// 水平四邻。
const FLAT: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

impl Bot {
    /// 用机器加工 `lots` 份。
    pub(crate) fn process(
        &mut self,
        station: &str,
        w: &Way,
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        let at = self.powered(station, depth)?;
        self.choose(at, w)?;
        for (k, c) in &w.inputs {
            self.feed(at, k, c * lots)?;
        }
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let made = self.await_batch(at, w, lots, depth);
        self.diary.doing = was;
        self.collect(at)?;
        made
    }

    fn await_batch(&mut self, at: BlockPos, w: &Way, lots: u32, depth: u32) -> Result<(), Stuck> {
        let most = w.secs * f64::from(lots) * PATIENCE + 30.0;
        let mut spent = 0.0;
        while spent < most {
            self.wait(1.0);
            spent += 1.0;
            let Some(ind) = self.game.industry() else {
                return Err("没有工业".into());
            };
            let made: u32 = ind
                .read_machine(at, |unit| unit.output.items().iter().map(|(_, n)| *n).sum())
                .unwrap_or(0);
            if made >= w.out * lots {
                return Ok(());
            }
            if (spent as u32).is_multiple_of(20) {
                self.stoke(depth)?;
            }
        }
        let why = self
            .game
            .machine_status(at, &self.items)
            .unwrap_or_default();
        Err(format!("{} 等了 {most:.0} 秒没做完：{why}", self.name(at)))
    }

    /// 把要做的配方点上。默认配方就对的不用点。
    fn choose(&mut self, at: BlockPos, w: &Way) -> Result<(), Stuck> {
        let ids: Vec<u32> = w
            .inputs
            .iter()
            .filter_map(|(k, _)| Some(self.items.id(k)?.0))
            .collect();
        let want = self
            .book
            .product(w)
            .and_then(|k| Some(self.items.id(&k)?.0));
        let Some(ind) = self.game.industry() else {
            return Err("没有工业".into());
        };
        let id = ind.shop.recipes_at(at).iter().find_map(|r| {
            let fits = r.outputs.first().map(|o| o.0) == want
                && r.inputs.len() == ids.len()
                && r.inputs.iter().all(|(i, _)| ids.contains(i));
            fits.then_some(r.id)
        });
        let id = id.ok_or_else(|| format!("机器上选不到 {:?}", w.how))?;
        if ind.machine_recipe(at) == Some(id) {
            return Ok(());
        }
        ind.set_machine_recipe(at, Some(id))?;
        self.diary.all.clicks += 2;
        self.wait(0.5);
        Ok(())
    }

    /// 手持原料右键放进去。
    fn feed(&mut self, at: BlockPos, key: &str, n: u32) -> Result<(), Stuck> {
        let before = self.have(key);
        for _ in 0..12 {
            if before - self.have(key) >= n {
                return Ok(());
            }
            self.face(at)?;
            self.hold(key)?;
            let had = self.have(key);
            self.tap(at, false)?;
            if self.have(key) == had {
                break;
            }
        }
        match before - self.have(key) {
            0 => Err(format!("{} 不收 {key}", self.name(at))),
            _ => Ok(()),
        }
    }

    /// 空手潜行右键取成品。
    fn collect(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.face(at)?;
        self.empty_hand()?;
        self.tap(at, true)
    }

    fn tap(&mut self, at: BlockPos, sneak: bool) -> Result<(), Stuck> {
        let point = self
            .sight_on(at)
            .ok_or_else(|| format!("看不见 {}", self.name(at)))?;
        self.aim(point);
        let mouse_delta = self.turn_to(point).0;
        let mut input = FrameInput {
            mouse_delta,
            use_pressed: true,
            ..FrameInput::default()
        };
        input.movement.sneak = sneak;
        self.tick(input);
        self.settle();
        Ok(())
    }

    /// 摆在电缆旁边的一台机器；没有就新摆，没有发电机也一起摆。
    fn powered(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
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
                    None => self.set_near(station)?,
                }
            }
        };
        if !self.touches(at, "cable") {
            self.wire_up(at, depth)?;
        }
        self.stoke(depth)?;
        Ok(at)
    }

    fn touches(&self, at: BlockPos, what: &str) -> bool {
        FLAT.iter()
            .any(|d| self.name(at.offset(*d)).ends_with(what))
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
    fn stands(&self, p: BlockPos) -> bool {
        !self.is_solid(p)
            && self.is_solid(p.offset([0, -1, 0]))
            && !self.is_solid(p.offset([0, 1, 0]))
            && !self.name(p).contains("water")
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

    fn reach_to_place(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.go(mid(at), &move |_, p| {
            let far = mid(p).distance(mid(at));
            (1.4..3.6).contains(&far)
        })
    }

    /// 发电机快没燃料就添一把。
    fn stoke(&mut self, depth: u32) -> Result<(), Stuck> {
        let Some(at) = self.placed("generator") else {
            return Ok(());
        };
        let Some(tank) = self.game.industry().and_then(|i| i.generator_fuel(at)) else {
            return Err("发电机不见了".into());
        };
        if tank.fuel * 3 > tank.cap {
            return Ok(());
        }
        let have = tank.fuel_keys.iter().find(|k| self.free(k) > 0).cloned();
        let key = match have {
            Some(k) => k,
            None => {
                let mut keys = tank.fuel_keys.clone();
                keys.sort_by(|a, b| self.book.cost(a).total_cmp(&self.book.cost(b)));
                let key = keys.first().ok_or("发电机没有能烧的")?.clone();
                self.obtain(&key, 6, depth + 1)?;
                key
            }
        };
        self.feed(at, &key, 1)
    }
}
