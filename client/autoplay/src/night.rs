//! 过夜和收尸：天黑了睡觉或者躲进地里，死了回去把遗物箱里的东西拿回来。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::make::boxed;
use mw_world::{BlockPos, ToolKind};

/// 下矿带几根原木。
const SPARE_WOOD: u32 = 6;
/// 出门必带。
const KIT: [&str; 2] = ["wooden_sword", "bed"];
/// 没有床时靠着它过夜。
const FIRE: &str = "campfire";

/// 遗物箱去取几次还拿不到就算了。
const MOST_TRIPS: u32 = 3;

impl Bot {
    /// 现在是不是夜里。
    pub fn dark(&self) -> bool {
        self.game.environment_view().is_night
    }

    /// 头顶有土石盖着。树叶不算。
    pub fn covered(&self) -> bool {
        let c = self.cell();
        self.game
            .surface_below(c.x, c.z, c.y + 60, 60)
            .is_some_and(|y| y > c.y && !self.name(BlockPos::new(c.x, y, c.z)).contains("leaves"))
    }

    /// 天黑时还在地面上，就先把夜过了再说。过不去也不拦着，照旧赶路。
    pub fn mind_night(&mut self) {
        if self.resting || !self.dark() || self.covered() {
            return;
        }
        self.resting = true;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        if let Err(e) = self.sleep() {
            self.diary.note(format!("没能睡觉：{e}"));
            if let Err(e) = self.dig_in() {
                self.diary.note(format!("没能躲进地里：{e}"));
            }
        }
        self.diary.doing = was;
        self.resting = false;
    }

    /// 床占两格，床头朝背对人的方向伸出去，那一格也得空着、底下实。
    pub(crate) fn roomy(&self, p: BlockPos, x: i32, z: i32) -> bool {
        let out = if x.abs() >= z.abs() {
            [x.signum(), 0, 0]
        } else {
            [0, 0, z.signum()]
        };
        let head = p.offset(out);
        !self.is_solid(head) && self.is_solid(head.offset([0, -1, 0]))
    }

    /// 摆下床或篝火，睡到天亮，再收走。没有床就靠着火睡，火现做也便宜。
    fn sleep(&mut self) -> Result<(), Stuck> {
        // 床要两格平地，摆不开就改靠篝火过夜。
        let bed = if self.have("bed") > 0 {
            self.set_near("bed").ok()
        } else {
            None
        };
        let (item, spot) = match bed {
            Some(spot) => ("bed", spot),
            None => {
                if self.have(FIRE) == 0 {
                    self.get(FIRE, 1)?;
                }
                (FIRE, self.set_near(FIRE)?)
            }
        };
        let mut slept = false;
        for _ in 0..4 {
            self.open(spot, |_| true)?;
            self.wait(0.3);
            slept = !self.dark();
            if slept {
                break;
            }
        }
        let had = self.have(item);
        // 半路被怪打断就再拆一次，家当可不能丢下。
        if self.break_cell(spot).is_err() {
            self.face(spot)?;
            self.break_cell(spot)?;
        }
        self.pick_up(item, had);
        if slept {
            Ok(())
        } else {
            Err(format!("右键 {item} 没睡着"))
        }
    }

    /// 往下挖三格，封上头顶，等天亮。
    fn dig_in(&mut self) -> Result<(), Stuck> {
        for _ in 0..3 {
            let below = self.cell().offset([0, -1, 0]);
            self.go(crate::path::mid(below), &move |_, p| p.y <= below.y)?;
        }
        let lid = self.cell().offset([0, 2, 0]);
        if !self.is_solid(lid) {
            let brick = self.filler()?;
            self.place_at(brick, lid)?;
            self.mine.remove(&[lid.x, lid.y, lid.z]);
        }
        self.diary.note("没睡成，在地里干等天亮");
        while self.dark() {
            self.wait(1.0);
        }
        Ok(())
    }

    /// 眼下最好找的原木。
    fn nearest_wood(&mut self) -> &'static str {
        let me = self.feet();
        let mut best = (f32::INFINITY, "log");
        for k in ["log", "log_birch", "log_pine", "log_redwood"] {
            let Some(b) = self.items.id(k).and_then(|i| self.bindings().block_of(i)) else {
                continue;
            };
            let Some(at) = self.sense.known(&self.game, b, me, 1).first().copied() else {
                continue;
            };
            let far = crate::path::mid(at).distance(me);
            if far < best.0 {
                best = (far, k);
            }
        }
        best.1
    }

    /// 备齐出门的家当：镐、剑、床。死后东西没了也靠它从头再来。
    pub fn kit(&mut self) {
        if self.resting || self.kitting {
            return;
        }
        self.kitting = true;
        let chasing = std::mem::take(&mut self.chasing);
        // 已经留给别的目标、手里也确实有的料不动；死后丢了的不必先补。
        let kept = self.kept.clone();
        let held: Vec<_> = kept.keys().map(|k| (k.clone(), self.have(k))).collect();
        for (k, n) in held {
            self.kept.entry(k).and_modify(|v| *v = n.min(*v));
        }
        let mut lack = Vec::new();
        if self.best_tool(ToolKind::Pickaxe).is_none() {
            lack.extend(self.get("wooden_pick", 1).err());
        }
        // 下矿带够木头，镐断了就地再做，不用爬回地面砍树。
        if ["log", "log_birch", "log_pine", "log_redwood"]
            .iter()
            .map(|k| self.have(k))
            .sum::<u32>()
            < SPARE_WOOD
        {
            let wood = self.nearest_wood();
            lack.extend(self.get(wood, SPARE_WOOD).err());
        }
        for k in KIT {
            if k != "wooden_sword" || !self.armed() {
                lack.extend(self.get(k, 1).err());
            }
        }
        for e in lack {
            self.diary.note(format!("家当没备齐：{e}"));
        }
        self.chasing = chasing;
        self.kept = kept;
        self.kitting = false;
    }

    /// 死过的话，天亮后回去拿遗物箱。
    pub fn fetch_grave(&mut self) {
        if self.resting || self.dark() {
            return;
        }
        let Some((at, tries)) = self.graves.pop() else {
            return;
        };
        self.resting = true;
        if let Err(e) = self.empty_grave(at) {
            self.diary.note(format!("遗物箱没拿到：{e}"));
            if tries + 1 < MOST_TRIPS {
                self.graves.push((at, tries + 1));
            }
        }
        self.resting = false;
    }

    fn empty_grave(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.open(at, |o| o.chest.is_some())?;
        let full = |s: &mut Self| {
            let chest = s.game.chest_at(at)?;
            let chest = chest.read().unwrap_or_else(|e| e.into_inner());
            let slots = chest.slots().iter().enumerate();
            Some(
                slots
                    .filter_map(|(i, s)| Some((i, (*s)?.count)))
                    .collect::<Vec<_>>(),
            )
        };
        for (slot, count) in full(self).ok_or("遗物箱不见了")? {
            self.click(boxed(at, 0, slot, count))?;
        }
        Ok(())
    }
}
