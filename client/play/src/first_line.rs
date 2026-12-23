//! 开局目标：从出生到第一条自动化产线的进度。只看玩家拿到过什么、产线有没有在动，
//! 不改任何规则。进度只进不退：做出来的东西摆进世界或用掉之后仍然算数。

/// 开局的动力：木水轮；离水远的地方可以换成风机机舱。
const WHEEL: &str = "waterwheel_t0";
const WHEEL_AWAY_FROM_WATER: &str = "wind_hub";

/// 目标里要拿到过的物品键，按位记录。
const ITEMS: [&str; 9] = [
    "workbench",
    "wooden_pick",
    "chest",
    "furnace",
    "copper_pick",
    "iron_ingot",
    WHEEL,
    "crusher",
    "hopper",
];

/// 每一步需要拿到过的物品（[`ITEMS`] 的下标）。最后还有一步“产线自己动起来”。
const STEPS: [&[usize]; 9] = [&[0], &[1], &[2], &[3], &[4], &[5], &[6], &[7], &[8, 2]];

/// 总步数，含最后一步。
pub const FIRST_LINE_STEPS: usize = STEPS.len() + 1;

/// 玩家的开局进度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirstLine {
    seen: u16,
    done: bool,
}

impl FirstLine {
    /// 记下现在手里有什么；`has` 按物品键查背包。
    pub fn note_items(&mut self, has: impl Fn(&str) -> bool) {
        for (bit, key) in ITEMS.iter().enumerate() {
            let held = has(key) || (*key == WHEEL && has(WHEEL_AWAY_FROM_WATER));
            if self.seen & (1 << bit) == 0 && held {
                self.seen |= 1 << bit;
            }
        }
    }

    /// 产线已经在自己运转：整个目标完成。
    pub fn note_running(&mut self) {
        self.done = true;
    }

    /// 当前要做的一步（从 0 起）；全部完成为 `None`。后面的步骤做到了，前面的就算过了。
    pub fn current(&self) -> Option<usize> {
        if self.done {
            return None;
        }
        let complete = |step: &&[usize]| step.iter().all(|&b| self.seen & (1 << b) != 0);
        Some(STEPS.iter().rposition(complete).map_or(0, |i| i + 1))
    }

    /// 存进世界目录的文本。
    pub fn to_text(self) -> String {
        format!("{} {}", self.seen, u8::from(self.done))
    }

    /// 读回；认不出的内容按新开局处理。
    pub fn from_text(text: &str) -> Self {
        let mut parts = text.split_whitespace();
        let seen = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let done = parts.next() == Some("1");
        Self { seen, done }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_advance_with_what_was_ever_held_and_survive_a_save() {
        let mut goal = FirstLine::default();
        assert_eq!(goal.current(), Some(0));
        goal.note_items(|k| k == "workbench");
        assert_eq!(goal.current(), Some(1));
        goal.note_items(|_| false);
        assert_eq!(goal.current(), Some(1), "用掉了也算做过");
        goal.note_items(|k| k == "furnace");
        assert_eq!(goal.current(), Some(4), "下一步是挖铁要用的铜镐");
        let mut windy = goal;
        windy.note_items(|k| matches!(k, "copper_pick" | "iron_ingot"));
        assert_eq!(windy.current(), Some(6));
        windy.note_items(|k| k == "wind_hub");
        assert_eq!(windy.current(), Some(7), "风机也算动力");
        goal.note_items(|k| k == "crusher");
        assert_eq!(goal.current(), Some(8), "后面的做到了，前面的不再提示");
        assert_eq!(FirstLine::from_text(&goal.to_text()), goal);
        goal.note_running();
        assert_eq!(goal.current(), None);
        assert_eq!(FirstLine::from_text("坏内容"), FirstLine::default());
    }
}
