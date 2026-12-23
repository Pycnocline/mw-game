//! 加速、加固与伐木改装件。

use mw_coord::Coord;
use std::collections::{BTreeSet, VecDeque};

use crate::tool::{Shape, Stats, ToolState};

/// 伐木改装件一次最多砍倒的原木块数。
pub const TIMBER_MAX_BLOCKS: usize = 64;
/// 加速改装件 1 至 3 型的效率加成（百分比）。
pub const HASTE_PERCENT: [u32; 3] = [10, 20, 30];
/// 加固改装件 1 至 3 型的耐久加成（百分比）。
pub const REINFORCE_PERCENT: [u32; 3] = [20, 35, 50];

/// 方块坐标。
pub type Pos = (Coord, Coord, Coord);

/// 一件改装件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mod {
    /// 加速改装件，等级 1 至 3。
    Haste(u8),
    /// 加固改装件，等级 1 至 3。
    Reinforce(u8),
    /// 伐木改装件，仅斧可装。
    Timber,
}

/// 安装改装件失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModError {
    /// 等级不在 1 至 3。
    BadLevel,
    /// 伐木改装件只能装在斧上。
    AxeOnly,
}

/// 一把工具上已装的改装件。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Mods {
    list: Vec<Mod>,
}

fn pct(table: &[u32; 3], level: u8) -> u32 {
    table[usize::from(level) - 1]
}

impl Mods {
    /// 装上一件改装件；同类可以同时装多件，生效时取上限。
    pub fn install(&mut self, m: Mod, shape: Shape) -> Result<(), ModError> {
        match m {
            Mod::Haste(l) | Mod::Reinforce(l) if !(1..=3).contains(&l) => {
                return Err(ModError::BadLevel)
            }
            Mod::Timber if shape != Shape::Axe => return Err(ModError::AxeOnly),
            _ => {}
        }
        self.list.push(m);
        Ok(())
    }

    /// 已装的改装件。
    pub fn installed(&self) -> &[Mod] {
        &self.list
    }

    /// 效率加成百分比：同类取上限。
    pub fn haste_percent(&self) -> u32 {
        let top = self.list.iter().filter_map(|m| match m {
            Mod::Haste(l) => Some(pct(&HASTE_PERCENT, *l)),
            _ => None,
        });
        top.max().unwrap_or(0)
    }

    /// 耐久加成百分比：同类取上限。
    pub fn reinforce_percent(&self) -> u32 {
        let top = self.list.iter().filter_map(|m| match m {
            Mod::Reinforce(l) => Some(pct(&REINFORCE_PERCENT, *l)),
            _ => None,
        });
        top.max().unwrap_or(0)
    }

    /// 是否装有伐木改装件。
    pub fn has_timber(&self) -> bool {
        self.list.contains(&Mod::Timber)
    }

    /// 把加成作用到基础性能上，效率与耐久各自向下取整。
    pub fn apply(&self, base: &Stats) -> Stats {
        Stats {
            efficiency: base.efficiency * (100 + self.haste_percent()) / 100,
            durability: base.durability * (100 + self.reinforce_percent()) / 100,
            ..base.clone()
        }
    }
}

/// 伐木改装件砍树：从 `start` 起沿 26 邻域收集相连原木（`is_log` 只应认同一棵树），
/// 最多 64 块、按广度优先顺序；每块耗 1 点耐久，耐久耗尽即停。返回实际砍倒的坐标。
pub fn fell_tree(
    start: Pos,
    is_log: impl Fn(Pos) -> bool,
    tool: &mut ToolState,
    max: u32,
) -> Vec<Pos> {
    if !is_log(start) || tool.is_broken(max) {
        return Vec::new();
    }
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut order = Vec::new();
    while let Some(p) = queue.pop_front() {
        order.push(p);
        if order.len() == TIMBER_MAX_BLOCKS {
            break;
        }
        for (dx, dy, dz) in
            (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z))))
        {
            let n = (p.0 + dx, p.1 + dy, p.2 + dz);
            if is_log(n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    order.truncate(tool.remaining(max) as usize);
    tool.use_once(max, order.len() as u32);
    order
}
