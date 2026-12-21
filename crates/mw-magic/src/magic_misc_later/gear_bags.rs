//! 随身收纳袋与单品囊。

use super::gear::{POUCH_SLOTS, SINGLE_CAP};

/// 随身收纳袋：27 格个人库存，随身携带，不与背包合并。每格一种物品，堆叠上限由调用方给。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pouch {
    slots: Vec<Option<(String, u32)>>,
}

impl Default for Pouch {
    fn default() -> Self {
        Self {
            slots: vec![None; POUCH_SLOTS],
        }
    }
}

impl Pouch {
    /// 放入物品，先补已有同种的格再占空格，返回放不下的件数。
    pub fn insert(&mut self, id: &str, mut n: u32, stack_max: u32) -> u32 {
        for pass in 0..2 {
            for slot in &mut self.slots {
                match slot {
                    Some((k, c)) if pass == 0 && k == id => {
                        let add = n.min(stack_max - *c);
                        *c += add;
                        n -= add;
                    }
                    None if pass == 1 && n > 0 => {
                        let add = n.min(stack_max);
                        *slot = Some((id.to_owned(), add));
                        n -= add;
                    }
                    _ => {}
                }
            }
        }
        n
    }

    /// 取出至多 `n` 件，返回实际取出数；先取靠后的格，空格清为 `None`。
    pub fn take(&mut self, id: &str, mut n: u32) -> u32 {
        let want = n;
        for slot in self.slots.iter_mut().rev() {
            if let Some((k, c)) = slot {
                if k == id {
                    let t = n.min(*c);
                    *c -= t;
                    n -= t;
                    if *c == 0 {
                        *slot = None;
                    }
                }
            }
        }
        want - n
    }

    /// 某种物品的总件数。
    pub fn count(&self, id: &str) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|(k, _)| k == id)
            .map(|(_, c)| *c)
            .sum()
    }

    /// 已用格数。
    pub fn used(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// 全部格子，长度恒为 [`POUCH_SLOTS`]。
    pub fn slots(&self) -> &[Option<(String, u32)>] {
        &self.slots
    }

    /// 从存档还原；格数不符或有零件数的格返回 `None`。
    pub fn from_slots(slots: Vec<Option<(String, u32)>>) -> Option<Self> {
        let ok = slots.len() == POUCH_SLOTS && slots.iter().flatten().all(|(_, c)| *c > 0);
        ok.then_some(Self { slots })
    }
}

/// 单品囊：只存一种方块，至多 4,096 个，手持直接放置。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SingleBag {
    block: Option<String>,
    count: u32,
}

impl SingleBag {
    /// 放入方块；空囊记住种类，之后只收同种。返回放不下或种类不符的件数。
    pub fn put(&mut self, id: &str, n: u32) -> u32 {
        match &self.block {
            Some(k) if k != id => return n,
            None => self.block = Some(id.to_owned()),
            _ => {}
        }
        let add = n.min(SINGLE_CAP - self.count);
        self.count += add;
        n - add
    }

    /// 手持放置一个，返回方块标识；空了则种类解除。
    pub fn place_one(&mut self) -> Option<String> {
        let id = self.block.clone()?;
        self.count -= 1;
        if self.count == 0 {
            self.block = None;
        }
        Some(id)
    }

    /// 当前件数。
    pub fn count(&self) -> u32 {
        self.count
    }

    /// 囊里的方块种类，空囊为 `None`。
    pub fn block(&self) -> Option<&str> {
        self.block.as_deref()
    }

    /// 从存档还原；种类与件数不一致或超过容量返回 `None`。
    pub fn from_parts(block: Option<String>, count: u32) -> Option<Self> {
        let ok = (block.is_some() == (count > 0)) && count <= SINGLE_CAP;
        ok.then_some(Self { block, count })
    }
}
