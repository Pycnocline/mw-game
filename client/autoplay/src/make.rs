//! 合成、烧炼、浇铸，以及“我要若干件某物”这件事本身：挑最省的做法，把缺的料逐层补齐。

use crate::bot::{Bot, Stuck};
use crate::hands::inv;
use crate::know::{How, Way};
use mw_items::{Kind, Recipe};
use mw_play::{Action, ContainerOp};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 逐层补料最多几层。
const DEEPEST: u32 = 24;
/// 一次合成最多做几份，受合成格堆叠和一次取成品的上限限制。
const MOST_BATCH: u32 = 64;

impl Bot {
    /// 弄到若干件没被留用的 `item`。
    pub fn get(&mut self, item: &str, n: u32) -> Result<(), Stuck> {
        self.obtain(item, n, 0)
    }

    pub(crate) fn obtain(&mut self, item: &str, n: u32, depth: u32) -> Result<(), Stuck> {
        if self.free(item) >= n {
            return Ok(());
        }
        self.fetch(item, n);
        if self.free(item) >= n {
            return Ok(());
        }
        if self.late() {
            return Err(format!("超过时限，还没拿到 {item}"));
        }
        if depth > DEEPEST || self.chasing.iter().any(|k| k == item) {
            return Err(format!("{item} 的做法绕成了圈"));
        }
        self.chasing.push(item.to_owned());
        let out = self.best_way(item, n, depth);
        self.chasing.pop();
        out
    }

    fn best_way(&mut self, item: &str, n: u32, depth: u32) -> Result<(), Stuck> {
        let mut ways: Vec<Way> = self.book.ways(item).to_vec();
        ways.retain(|w| self.book.way_cost(&self.items, w).is_finite());
        if ways.is_empty() {
            return Err(format!("{item} 没有任何拿得到的来源"));
        }
        // 正在凑的东西又当料或当工位用，这条做法走不通。
        ways.retain(|w| !self.chasing.iter().any(|k| w.needs(k)));
        if ways.is_empty() {
            return Err(format!("{item} 的做法全都绕成了圈"));
        }
        let price = |w: &Way| {
            // 手里有现成料的做法先用。
            let short: f64 = w
                .inputs
                .iter()
                .map(|(k, c)| (k, c.saturating_sub(self.free(k))))
                .filter(|(_, c)| *c > 0)
                .map(|(k, c)| f64::from(c) * self.book.cost(k) + self.hunt(k))
                .sum();
            // 还没有的工位要现做，整个算进这一次。
            let station = match w.station() {
                Some(s) if self.free(s) == 0 && self.placed(s).is_none() => self.book.cost(s),
                _ => 0.0,
            };
            // 眼下没见过的方块还得去找。
            let hunt = match w.how {
                How::Dig(b, _) if self.sense.count(b) == 0 => 60.0,
                _ => 0.0,
            };
            (short + w.secs) / f64::from(w.out) + (station + hunt) / f64::from(n)
        };
        ways.sort_by(|a, b| price(a).total_cmp(&price(b)));
        let mut why = String::new();
        for w in ways.iter().take(3) {
            match self.follow(item, w, n, depth) {
                Ok(()) => return Ok(()),
                Err(e) if self.late() => return Err(e),
                // 最省的做法为什么不成最要紧；“绕成了圈”不说明问题，有别的原因就换掉。
                Err(e) if why.is_empty() || why.contains("绕成了圈") => why = e,
                Err(_) => {}
            }
        }
        Err(why)
    }

    /// 只能挖来、眼下又没见过的东西，加上去找的时间。
    fn hunt(&self, item: &str) -> f64 {
        let ways = self.book.ways(item);
        let unseen = |w: &Way| matches!(w.how, How::Dig(b, _) if self.sense.count(b) == 0);
        if !ways.is_empty() && ways.iter().all(unseen) {
            60.0
        } else {
            0.0
        }
    }

    fn follow(&mut self, item: &str, w: &Way, n: u32, depth: u32) -> Result<(), Stuck> {
        if let How::Dig(block, need) = &w.how {
            if let Some((kind, tier)) = need {
                self.arm(*kind, *tier, depth)?;
            }
            return self.dig_for(item, *block, n);
        }
        let mut redo = 0;
        while self.free(item) < n {
            let before = self.free(item);
            let lots = (n - before).div_ceil(w.out).min(self.batch(w));
            self.supply(&w.inputs, lots, depth)?;
            let deaths = self.diary.all.deaths;
            let done = self.carry_out(w, lots, depth);
            for (k, c) in &w.inputs {
                self.release(k, c * lots);
            }
            // 半路死了丢了料，重新备一遍。
            let short = done.as_ref().is_err_and(|e| {
                e.contains("时少了") || e.contains("手上没有") || self.write_off(e, w)
            });
            if (self.diary.all.deaths > deaths || short) && redo < 4 && self.free(item) <= before {
                redo += 1;
                continue;
            }
            done?;
            if self.free(item) <= before {
                return Err(format!("照 {:?} 做了，{item} 却没有变多", w.how));
            }
        }
        Ok(())
    }

    fn batch(&self, w: &Way) -> u32 {
        let bulky = w.inputs.iter().map(|(_, c)| *c).max().unwrap_or(1);
        (MOST_BATCH / bulky.max(1)).max(1)
    }

    /// 备齐 `lots` 份料并留用。后备的料会挪用先备的时，留用让它另找来源。
    pub(crate) fn supply(
        &mut self,
        inputs: &[(String, u32)],
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        for (i, (k, c)) in inputs.iter().enumerate() {
            if let Err(e) = self.obtain(k, c * lots, depth + 1) {
                for (k, c) in &inputs[..i] {
                    self.release(k, c * lots);
                }
                return Err(e);
            }
            self.keep(k, c * lots);
        }
        Ok(())
    }

    /// 备一把够格的工具。
    pub fn arm(&mut self, kind: mw_world::ToolKind, tier: u8, depth: u32) -> Result<(), Stuck> {
        if self.best_tool(kind).is_some_and(|(_, t)| t.tier >= tier) {
            return Ok(());
        }
        let tools = self.book.tools(&self.items, kind, tier);
        let key = tools
            .first()
            .ok_or_else(|| format!("没有 {tier} 级的 {kind:?} 可做"))?
            .clone();
        self.obtain(&key, 1, depth + 1)
    }

    fn carry_out(&mut self, w: &Way, lots: u32, depth: u32) -> Result<(), Stuck> {
        match &w.how {
            How::Grid(id) => self.craft(id, lots, depth),
            How::Smelt(_) => self.smelt(&w.inputs, lots, w.secs, depth),
            How::Cast(i) => self.cast(*i, depth),
            How::Machine(station, _) => self.process(station, w, lots, depth),
            How::Melt(from, to, _) => self.pour(from, to, w, lots, depth),
            How::Dig(..) => Ok(()),
        }
    }

    /// 在随身合成格或工作台上做 `lots` 份。
    fn craft(&mut self, id: &str, lots: u32, depth: u32) -> Result<(), Stuck> {
        let recipe = self
            .recipes
            .get(id)
            .cloned()
            .ok_or_else(|| format!("没有配方 {id}"))?;
        let cells = layout(&recipe);
        let small = recipe.station == "hand";
        let bench = if small {
            None
        } else {
            Some(self.station("workbench", depth)?)
        };
        if let Some(at) = bench {
            self.open(at, |o| o.bench)?;
        }
        // 上次做到一半留在合成格里的料先收回来。
        self.click(inv(7, 0, 0, 0))?;
        self.tidy()?;
        for (slot, item) in cells {
            let mut left = lots;
            while left > 0 {
                let key = self.items.get(item).key.clone();
                let from = self
                    .slot_of(&key)
                    .ok_or_else(|| format!("合成时少了 {key}"))?;
                let there = self.inv.inv.get(from).map_or(0, |s| s.count).min(left);
                self.click_slot(from)?;
                self.put(slot, 4, there)?;
                if self.inv.cursor.0.is_some() {
                    self.click_slot(from)?;
                }
                left -= there;
            }
        }
        let dim = if small { 2 } else { 3 };
        let made = self.click(Action::Craft { dim, mode: 1 });
        self.click(inv(7, 0, 0, 0))?;
        made.map_err(|e| format!("做 {id}：{e}"))
    }

    /// 右键打开一个窗口，`is` 核对开的是不是要的那个。
    pub fn open(
        &mut self,
        at: BlockPos,
        is: fn(&mw_play::FrameOutput) -> bool,
    ) -> Result<(), Stuck> {
        self.face(at)?;
        let point = self
            .sight_on(at)
            .ok_or_else(|| format!("看不见 {}", self.name(at)))?;
        self.empty_hand()?;
        self.aim(point);
        for _ in 0..5 {
            let mouse_delta = self.turn_to(point).0;
            self.tick(FrameInput {
                mouse_delta,
                use_pressed: true,
                ..FrameInput::default()
            });
            if self.last.as_ref().is_some_and(is) {
                return Ok(());
            }
            self.settle();
        }
        let dir = (point - self.eye()).normalize_or_zero();
        Err(format!(
            "右键 {} 没有打开窗口（{},{},{}），准星落在 {:?}，手里 {:?}，提示 {:?}",
            self.name(at),
            at.x,
            at.y,
            at.z,
            self.game.pick_far(self.eye(), dir, 5.0),
            self.inv.held().map(|s| self.items.get(s.item).key.clone()),
            self.last.as_ref().map(|o| o.notices.clone())
        ))
    }
}

/// 容器操作：0 取出，4 从光标放下。
pub fn boxed(at: BlockPos, kind: u8, slot: usize, count: u32) -> Action {
    Action::Container {
        pos: [at.x, at.y, at.z],
        op: ContainerOp {
            kind,
            slot: slot as u16,
            count,
        },
    }
}

/// 配方摊到行宽 3 的合成格上，每格放什么。
fn layout(r: &Recipe) -> Vec<(usize, mw_items::ItemId)> {
    match &r.kind {
        Kind::Shaped { w, cells, .. } => cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some((i / w * 3 + i % w, (*c)?)))
            .collect(),
        Kind::Shapeless(items) => {
            let w = if r.station == "hand" { 2 } else { 3 };
            items
                .iter()
                .enumerate()
                .map(|(i, id)| (i / w * 3 + i % w, *id))
                .collect()
        }
        Kind::Process { .. } => Vec::new(),
    }
}
