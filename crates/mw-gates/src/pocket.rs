//! 试验地块。真实生产记录由主世界写入，地块内部只能用虚拟物料。
use crate::codec::{put_string, Reader};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Real,
    Virtual,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    pub item: String,
    pub count: u32,
    pub origin: Origin,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plot {
    inside: bool,
    locker: Vec<Stack>,
    produced: BTreeSet<String>,
}

impl Plot {
    pub fn contains(min: [i64; 3], pos: [i64; 3]) -> bool {
        pos.into_iter()
            .zip(min)
            .all(|(p, start)| p >= start && p.abs_diff(start) < 64)
    }
    pub fn locker(&self) -> &[Stack] {
        &self.locker
    }
    pub fn inside(&self) -> bool {
        self.inside
    }

    pub fn record_produced(&mut self, stack: &Stack) -> bool {
        stack.origin == Origin::Real
            && stack.count > 0
            && !stack.item.is_empty()
            && self.produced.insert(stack.item.clone())
    }
    pub fn can_draw(&self, item: &str) -> bool {
        self.produced.contains(item)
    }
    pub fn draw(&self, item: &str, count: u32) -> Option<Stack> {
        (self.inside && self.can_draw(item) && count > 0).then(|| Stack {
            item: item.to_owned(),
            count,
            origin: Origin::Virtual,
        })
    }

    pub fn enter(&mut self, inv: &mut Vec<Stack>) {
        self.inside = true;
        for s in std::mem::take(inv) {
            if s.origin == Origin::Real {
                self.locker.push(s);
            } else {
                inv.push(s);
            }
        }
    }
    pub fn leave(&mut self, inv: &mut Vec<Stack>) -> Vec<Stack> {
        let mut cleared = vec![];
        for s in std::mem::take(inv) {
            if s.origin == Origin::Virtual {
                cleared.push(s);
            } else {
                inv.push(s);
            }
        }
        inv.append(&mut self.locker);
        self.inside = false;
        cleared
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.inside as u8];
        b.extend((self.locker.len() as u64).to_le_bytes());
        for s in &self.locker {
            put_string(&mut b, &s.item);
            b.extend(s.count.to_le_bytes());
        }
        b.extend((self.produced.len() as u64).to_le_bytes());
        for item in &self.produced {
            put_string(&mut b, item);
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let inside = r.flag()?;
        let mut locker = vec![];
        let n = r.u64()?;
        if !inside && n != 0 {
            return Err("离开后寄存柜不为空");
        }
        for _ in 0..n {
            locker.push(Stack {
                item: r.string()?,
                count: r.u32()?,
                origin: Origin::Real,
            });
        }
        let mut produced = BTreeSet::new();
        for _ in 0..r.u64()? {
            let item = r.string()?;
            if item.is_empty() || !produced.insert(item) {
                return Err("生产记录无效");
            }
        }
        r.end()?;
        Ok(Self {
            inside,
            locker,
            produced,
        })
    }
}

pub fn transfer_out(s: &Stack) -> Result<(), &'static str> {
    match s.origin {
        Origin::Real => Ok(()),
        Origin::Virtual => Err("虚拟物品不能离开试验地块"),
    }
}
