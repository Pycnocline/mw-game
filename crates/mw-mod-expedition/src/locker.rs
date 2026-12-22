//! 维修间物资柜：地图自带的一份物资，经出货盘取走，取完不再刷新。

use mw_expedition::map::LOCKER;
use mw_expedition::rules::LOCKER as LOOT;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const LOCKER_ID: &str = LOCKER;

/// 物资柜状态：各项还在柜里的件数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locker {
    left: Vec<u32>,
}

/// 物资柜的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockerView {
    /// 还在柜里的（物品键、件数）。
    pub left: Vec<(&'static str, u32)>,
}

impl Site for Locker {
    const ID: &'static str = LOCKER_ID;
    type View = LockerView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self {
            left: LOOT.iter().map(|l| l.1).collect(),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let ("unload", [item, n]) = (op, args) else {
            return Err("物资柜命令无效".into());
        };
        let n: u32 = parse(n)?;
        let i = LOOT
            .iter()
            .position(|l| l.0 == *item)
            .ok_or("柜里没有这种东西")?;
        self.left[i] = self.left[i].checked_sub(n).ok_or("柜里不够")?;
        Ok(Vec::new())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> LockerView {
        LockerView {
            left: LOOT
                .iter()
                .zip(&self.left)
                .filter(|(_, &n)| n > 0)
                .map(|(l, &n)| (l.0, n))
                .collect(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        self.left.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != LOOT.len() * 4 {
            return Err("物资柜存档长度错误".into());
        }
        let left: Vec<u32> = bytes
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        if left.iter().zip(&LOOT).any(|(&n, l)| n > l.1) {
            return Err("物资柜存量超出初始值".into());
        }
        Ok(Self { left })
    }
}

impl Stocked for LockerView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.left
            .iter()
            .map(|&(item, n)| (item.to_owned(), u64::from(n)))
            .collect()
    }
}
