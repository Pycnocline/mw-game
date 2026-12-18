pub const SLOTS: usize = 9;

/// 快捷栏的选择模型。格内物品由背包系统持有。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hotbar {
    selected: usize,
}

impl Hotbar {
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// 越界的编号忽略。
    pub fn select(&mut self, slot: usize) {
        if slot < SLOTS {
            self.selected = slot;
        }
    }

    /// 正值向后，负值向前，首尾相接。
    pub fn scroll(&mut self, notches: i32) {
        self.selected = (self.selected as i32 + notches).rem_euclid(SLOTS as i32) as usize;
    }
}
