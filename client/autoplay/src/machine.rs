//! 用机器：点好配方、放料、等、取成品。全用右键，不开窗口；要指定配方时算点一下窗口。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::Way;
use mw_items::{ItemId, ItemStack};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 加工时间按估计的几倍等，超过就算停工。
const PATIENCE: f64 = 6.0;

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
        // 上一批留下的成品和余料会占住格子，也会让这台机器做成别的东西。
        self.collect(at)?;
        self.unload(at)?;
        self.choose(at, w, &w.inputs)?;
        let mut fits = lots;
        for (k, c) in &w.inputs {
            fits = fits.min(self.feed(at, k, c * lots)? / c);
        }
        if fits == 0 {
            self.unload(at)?;
            return Err(format!("{} 放不下一份 {:?} 的料", self.name(at), w.how));
        }
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let made = self.await_batch(at, w, fits, depth);
        self.diary.doing = was;
        self.collect(at)?;
        self.unload(at)?;
        made
    }

    /// 开窗口把原料格里剩下的料拿回背包，每种算点一下。背包放不下的留在机器里。
    pub(crate) fn unload(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let rest = self
            .game
            .industry()
            .and_then(|i| i.read_machine(at, |unit| unit.input.items()))
            .unwrap_or_default();
        if rest.iter().all(|(_, n)| *n == 0) {
            return Ok(());
        }
        self.tidy()?;
        for (id, n) in rest {
            let Some(ind) = self.game.industry() else {
                return Err("没有工业".into());
            };
            let took = ind
                .with_machine(at, |unit| unit.input.extract(id, n))
                .unwrap_or(0);
            if took == 0 {
                continue;
            }
            let stack = ItemStack::new(ItemId(id), took);
            if let Some(over) = self.inv.give(&self.items, stack) {
                ind.with_machine(at, |unit| unit.input.insert(id, over.count));
            }
            self.diary.all.clicks += 1;
        }
        self.wait(0.5);
        Ok(())
    }

    pub(crate) fn await_batch(
        &mut self,
        at: BlockPos,
        w: &Way,
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        let product = self
            .book
            .product(w)
            .and_then(|k| Some(self.items.id(&k)?.0));
        let most = w.secs * f64::from(lots) * PATIENCE + 30.0;
        let mut spent = 0.0;
        while spent < most {
            self.wait(1.0);
            spent += 1.0;
            let Some(ind) = self.game.industry() else {
                return Err("没有工业".into());
            };
            let made: u32 = ind
                .read_machine(at, |unit| {
                    let items = unit.output.items();
                    let ours = items.iter().filter(|(id, _)| Some(*id) == product);
                    ours.map(|(_, n)| *n).sum()
                })
                .unwrap_or(0);
            if made >= w.out * lots {
                return Ok(());
            }
            if (spent as u32).is_multiple_of(20) {
                self.stoke(at, depth)?;
            }
        }
        let why = self
            .game
            .machine_status(at, &self.items)
            .unwrap_or_default();
        Err(format!("{} 等了 {most:.0} 秒没做完：{why}", self.name(at)))
    }

    /// 把要做的配方点上。默认配方就对的不用点。
    pub(crate) fn choose(
        &mut self,
        at: BlockPos,
        w: &Way,
        inputs: &[(String, u32)],
    ) -> Result<(), Stuck> {
        let ids: Vec<u32> = inputs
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

    /// 手持原料右键放进去，返回放进了几件。背包没有空格分不开时整叠放入，可能比 `n` 多。
    pub(crate) fn feed(&mut self, at: BlockPos, key: &str, n: u32) -> Result<u32, Stuck> {
        let before = self.have(key);
        for _ in 0..12 {
            if before - self.have(key) >= n || self.have(key) == 0 {
                break;
            }
            self.face(at)?;
            self.hold_some(key, n - (before - self.have(key)))?;
            let had = self.have(key);
            self.tap(at, false)?;
            if self.have(key) == had {
                break;
            }
        }
        match before - self.have(key) {
            0 => Err(format!("{} 不收 {key}", self.name(at))),
            put => Ok(put),
        }
    }

    /// 手上恰好拿 `n` 件：整叠比这多就先分出一叠来，没有空格就拿整叠。
    fn hold_some(&mut self, key: &str, n: u32) -> Result<(), Stuck> {
        let slot = self.slot_of(key).ok_or_else(|| format!("手上没有 {key}"))?;
        let has = self.inv.inv.get(slot).map_or(0, |s| s.count);
        match self.empty_slot() {
            Some(to) if has > n => {
                self.click_slot(slot)?;
                self.put(to, 5, n)?;
                self.click_slot(slot)?;
                self.hold_slot(to)
            }
            _ => self.hold_slot(slot),
        }
    }

    /// 空手潜行右键取成品，直到成品格空了。
    pub(crate) fn collect(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.tidy()?;
        for _ in 0..3 {
            self.face(at)?;
            self.empty_hand()?;
            // 蹲下看不见就走到紧挨着的格子再试。
            if self.tap(at, true).is_err() {
                self.beside(at)?;
                continue;
            }
            let left = self.game.industry().and_then(|i| {
                i.read_machine(at, |unit| {
                    unit.output.items().iter().map(|(_, n)| *n).sum::<u32>()
                })
            });
            if left.unwrap_or(0) == 0 {
                return Ok(());
            }
        }
        let free = self.inv.inv.slots().iter().filter(|s| s.is_none()).count();
        Err(format!(
            "{} 的成品取不出来，背包空 {free} 格",
            self.name(at)
        ))
    }

    /// 走到紧挨着 `at` 的一格。
    fn beside(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let near = move |bot: &Bot, p: BlockPos| {
            let d = (p.x - at.x).abs() + (p.z - at.z).abs();
            d == 1 && p.y == at.y && bot.stands(p)
        };
        self.go(crate::path::mid(at), &near)
    }

    fn tap(&mut self, at: BlockPos, sneak: bool) -> Result<(), Stuck> {
        let mut input = FrameInput::default();
        input.movement.sneak = sneak;
        // 蹲下眼睛会低一截，蹲稳了再瞄。
        for _ in 0..if sneak { 6 } else { 0 } {
            self.tick(input);
        }
        for _ in 0..12 {
            let point = self
                .sight_on(at)
                .ok_or_else(|| format!("看不见 {}", self.name(at)))?;
            let (mouse_delta, done) = self.turn_to(point);
            input.mouse_delta = mouse_delta;
            input.use_pressed = done;
            self.tick(input);
            if done {
                break;
            }
        }
        self.settle();
        Ok(())
    }
}
