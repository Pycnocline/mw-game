//! 手上的事：数东西、换手持、点背包格、丢掉没用的。每点一下都要花一点时间。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use mw_items::ItemId;
use mw_play::{Action, InvOp, FROM_HELD};
use mw_player::FrameInput;

/// 点一下鼠标、看清结果所花的时间，秒。
const CLICK_SECS: f32 = 0.15;
/// 快捷栏格数。
const BAR: usize = 9;

impl Bot {
    /// 物品编号。物品表里没有就是写错了键，直接当作做不下去。
    pub fn id(&self, key: &str) -> Result<ItemId, Stuck> {
        self.items.id(key).ok_or_else(|| format!("没有物品 {key}"))
    }

    /// 背包里有几件。
    pub fn have(&self, key: &str) -> u32 {
        self.items
            .id(key)
            .map_or(0, |i| self.inv.inv.count(i) + self.inv.pack.count(i))
    }

    /// 没被别的目标留用的有几件。
    pub fn free(&self, key: &str) -> u32 {
        self.have(key)
            .saturating_sub(self.kept.get(key).copied().unwrap_or(0))
    }

    /// 留用若干件。
    pub fn keep(&mut self, key: &str, n: u32) {
        *self.kept.entry(key.to_owned()).or_default() += n;
    }

    /// 取消留用。
    pub fn release(&mut self, key: &str, n: u32) {
        if let Some(k) = self.kept.get_mut(key) {
            *k = k.saturating_sub(n);
        }
    }

    /// 提交一个窗口动作，等它生效。被拒时返回原因。
    pub fn click(&mut self, action: Action) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Hands);
        self.game.take_action_results();
        self.game.queue_action(action);
        self.diary.all.clicks += 1;
        self.tick(FrameInput::default());
        let bad = self
            .game
            .take_action_results()
            .into_iter()
            .find(|r| r.action == action)
            .and_then(|r| r.outcome.err());
        self.wait(CLICK_SECS - crate::bot::DT);
        self.diary.doing = was;
        bad.map_or(Ok(()), |e| Err(format!("操作被拒 {action:?}：{e:?}")))
    }

    /// 点一下背包格。
    pub fn click_slot(&mut self, slot: usize) -> Result<(), Stuck> {
        self.click(inv(0, slot, 0, 0))
    }

    /// 从光标向一格放若干件；`section` 5 是主背包，4 是合成格。
    pub fn put(&mut self, slot: usize, section: u16, n: u32) -> Result<(), Stuck> {
        let n = u8::try_from(n).map_err(|_| "一次放太多".to_owned())?;
        self.click(inv(8, slot, section, n))
    }

    /// 有这件物品的第一格。
    pub fn slot_of(&self, key: &str) -> Option<usize> {
        let id = self.items.id(key)?;
        self.inv
            .inv
            .slots()
            .iter()
            .position(|s| s.is_some_and(|s| s.item == id))
    }

    /// 把物品换到手上。不在快捷栏就先搬过来。
    pub fn hold(&mut self, key: &str) -> Result<(), Stuck> {
        let slot = self.slot_of(key).ok_or_else(|| format!("手上没有 {key}"))?;
        self.hold_slot(slot)
    }

    /// 把某格换到手上。
    pub fn hold_slot(&mut self, slot: usize) -> Result<(), Stuck> {
        let bar = if slot < BAR {
            slot
        } else {
            let to = (0..BAR)
                .find(|&i| self.inv.inv.get(i).is_none())
                .unwrap_or(BAR - 1);
            self.click_slot(slot)?;
            self.click_slot(to)?;
            if self.inv.cursor.0.is_some() {
                self.click_slot(slot)?;
            }
            to
        };
        if self.inv.selected != bar {
            self.tick(FrameInput {
                slot_key: Some(bar),
                ..FrameInput::default()
            });
        }
        Ok(())
    }

    /// 空出手来。
    pub fn empty_hand(&mut self) -> Result<(), Stuck> {
        let bar = (0..BAR).find(|&i| self.inv.inv.get(i).is_none());
        let bar = match bar {
            Some(b) => b,
            None => {
                // 满得连一格都腾不出来，就握着镐去点，照样能开窗口。
                let Some(to) = self.empty_slot() else {
                    let pick = self
                        .best_tool(mw_world::ToolKind::Pickaxe)
                        .ok_or("背包全满，空不出手")?
                        .0;
                    return self.hold_slot(pick);
                };
                self.click_slot(BAR - 1)?;
                self.click_slot(to)?;
                BAR - 1
            }
        };
        self.tick(FrameInput {
            slot_key: Some(bar),
            ..FrameInput::default()
        });
        Ok(())
    }

    pub(crate) fn empty_slot(&self) -> Option<usize> {
        self.inv.inv.slots().iter().position(Option::is_none)
    }

    /// 背包快满时丢掉多余的土石。留一组垫脚用。
    pub fn tidy(&mut self) -> Result<(), Stuck> {
        const JUNK: [&str; 12] = [
            "dirt",
            "gravel",
            "cobble",
            "grass",
            "sand",
            "leaves",
            "limestone",
            "sandstone",
            "deep_stone",
            "red_sand",
            "clay",
            "stone",
        ];
        let free = self.inv.inv.slots().iter().filter(|s| s.is_none()).count();
        if free > 4 {
            return Ok(());
        }
        for key in JUNK {
            for _ in 0..4 {
                let many = self.free(key) > 96
                    || (key != "cobble" && self.free(key) > 0 && !self.kept.contains_key(key));
                if !many {
                    break;
                }
                let Some(slot) = self.slot_of(key) else { break };
                self.hold_slot(slot)?;
                let count = self.inv.held().map_or(0, |s| s.count);
                let aim = self.game.throw_aim();
                self.click(Action::Throw {
                    from: FROM_HELD,
                    count,
                    aim,
                })?;
            }
        }
        if self.room() < 6 && self.stow().is_ok() && self.room() > 6 {
            return Ok(());
        }
        // 土石丢完还是挤，箱子也用不上，就从最不值钱的一格丢起。
        // 丢在窄处会自己捡回来，所以只试几次，不硬等。
        for _ in 0..12 {
            if self.inv.inv.slots().iter().filter(|s| s.is_none()).count() >= 8 {
                break;
            }
            let Some(slot) = self.cheapest() else { break };
            self.hold_slot(slot)?;
            let count = self.inv.held().map_or(0, |s| s.count);
            let aim = self.game.throw_aim();
            self.diary.all.dropped += 1;
            self.click(Action::Throw {
                from: FROM_HELD,
                count,
                aim,
            })?;
        }
        if self.diary.loud {
            let all: Vec<_> = self
                .inv
                .inv
                .slots()
                .iter()
                .flatten()
                .map(|s| format!("{}×{}", self.items.get(s.item).key, s.count))
                .collect();
            eprintln!("    背包 {all:?} 留 {:?}", self.kept);
        }
        // 往丢的反方向走开几步，不然刚丢的又吸回来。
        let here = self.feet();
        let ahead = self
            .game
            .player()
            .look
            .direction()
            .with_y(0.0)
            .normalize_or(glam::Vec3::X);
        let side = move |p| (crate::path::mid(p) - here).dot(ahead);
        let away = move |_: &Bot, p| crate::path::mid(p).distance(here) > 4.5 && side(p) < 1.0;
        let _ = self.go(here - ahead * 5.0, &away);
        match self.empty_slot() {
            Some(_) => Ok(()),
            None => Err("背包全满，丢掉土石后仍没有空格".into()),
        }
    }

    /// 重新弄来最省事的一格：按来源表估的秒数乘件数。工具、床和留用的不算，没有来源的战利品算零。
    fn cheapest(&self) -> Option<usize> {
        let worth = |i: usize| {
            let s = self.inv.inv.get(i)?;
            let def = self.items.get(s.item);
            let kept = self.kept.get(&def.key).is_some_and(|n| *n > 0);
            if def.tool.is_some() || def.key.ends_with("_sword") || def.key == "bed" || kept {
                return None;
            }
            let secs = self.book.cost(&def.key);
            Some((
                if secs.is_finite() {
                    secs * f64::from(s.count)
                } else {
                    0.0
                },
                i,
            ))
        };
        (0..self.inv.inv.slots().len())
            .filter_map(worth)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|w| w.1)
    }

    /// 有把像样的武器。
    pub fn armed(&self) -> bool {
        ["iron_sword", "wooden_sword"]
            .iter()
            .any(|k| self.have(k) > 0)
    }

    /// 手上换成最好的武器：剑，其次斧，再次镐。
    pub fn take_best_weapon(&mut self) {
        for k in [
            "iron_sword",
            "wooden_sword",
            "iron_axe",
            "bronze_axe",
            "copper_axe",
            "wooden_axe",
            "iron_pick",
        ] {
            if self.slot_of(k).is_some() {
                let _ = self.hold(k);
                return;
            }
        }
    }
}

/// 背包操作。
pub fn inv(kind: u8, slot: usize, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot: slot as u16,
        slot2,
        button,
    })
}
