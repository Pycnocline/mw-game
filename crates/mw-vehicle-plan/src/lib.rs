//! 现成载具的图纸：每种车由哪些方块拼成，对应哪件“整车”物品。
//!
//! 只有数据，不依赖别的包。物品声明（`mw-packs`）、放下整车的单机与服务端宿主、
//! 以后产出整车的工厂都从这里取，图纸改了各处一起变。
//!
//! # 约定
//!
//! - 坐标 `[x, y, z]`，车头朝 -z，最低一层是 `y = 0`，左右以 `x = 0` 对称。
//! - 每份图纸恰好一个 [`CORE`]，也就是驾驶座；其余方块都和它连着。
//! - 方块写完整的方块名，有朝向的方块一律正面朝后。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod air;
mod land;
mod water;

use std::collections::BTreeMap;

/// 驾驶座的方块名。
pub const CORE: &str = "base:vehicle_core";

/// 全部图纸的编号。
pub const PLANS: [&str; 6] = ["car", "truck", "digger", "boat", "airship", "plane"];

/// “整车”物品键的开头，后面接图纸编号。
const KIT: &str = "vehicle_kit_";

/// 图纸里的一格。
pub type Cell = [i32; 3];

/// 一份图纸。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan(BTreeMap<Cell, &'static str>);

/// 按编号取图纸，没有这一种返回 `None`。
#[must_use]
pub fn plan(id: &str) -> Option<Plan> {
    let plan = match id {
        "car" => land::car(),
        "truck" => land::truck(),
        "digger" => land::digger(),
        "boat" => water::boat(),
        "airship" => air::airship(),
        "plane" => air::plane(),
        _ => return None,
    };
    Some(plan.grounded())
}

/// 一种载具对应的“整车”物品键。
#[must_use]
pub fn item_of(id: &str) -> String {
    format!("{KIT}{id}")
}

/// 物品键对应哪种载具；不是“整车”物品返回 `None`。
#[must_use]
pub fn plan_of(item: &str) -> Option<&'static str> {
    let id = item.strip_prefix(KIT)?;
    PLANS.into_iter().find(|p| *p == id)
}

impl Plan {
    /// 每一格放什么方块。
    pub fn cells(&self) -> impl Iterator<Item = (Cell, &'static str)> + '_ {
        self.0.iter().map(|(at, name)| (*at, *name))
    }

    /// 驾驶座在哪一格。
    #[must_use]
    pub fn core(&self) -> Cell {
        let found = self.0.iter().find(|(_, name)| **name == CORE);
        found.map_or([0; 3], |(at, _)| *at)
    }

    /// 拼一辆要的部件：方块名到格数。
    #[must_use]
    pub fn parts(&self) -> BTreeMap<&'static str, u32> {
        let mut out = BTreeMap::new();
        for name in self.0.values() {
            *out.entry(*name).or_default() += 1;
        }
        out
    }

    /// 往下挪到最低一层是 0。
    fn grounded(self) -> Self {
        let low = self.0.keys().map(|c| c[1]).min().unwrap_or(0);
        let down = |(c, name): (Cell, _)| ([c[0], c[1] - low, c[2]], name);
        Self(self.0.into_iter().map(down).collect())
    }

    fn put(&mut self, at: Cell, what: &'static str) {
        self.0.insert(at, what);
    }

    fn fill(&mut self, lo: Cell, hi: Cell, what: &'static str) {
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    self.put([x, y, z], what);
                }
            }
        }
    }

    /// 左右各一份。
    fn both(&mut self, lo: Cell, hi: Cell, what: &'static str) {
        self.fill(lo, hi, what);
        self.fill([-hi[0], lo[1], lo[2]], [-lo[0], hi[1], hi[2]], what);
    }
}

/// 图纸里用到的方块，名字写在一处。
mod kit {
    pub const PLANK: &str = "base:planks";
    pub const IRON: &str = "base:iron_block";
    pub const TRIM: &str = "base:copper_block";
    pub const GLASS: &str = "base:glass";
    pub const CLOTH: &str = "base:vehicle_envelope";
    pub const ENGINE: &str = "base:vehicle_engine";
    pub const WHEEL: &str = "base:vehicle_wheel";
    pub const BLADE: &str = "base:vehicle_propeller";
    pub const WING: &str = "base:vehicle_wing";
    pub const FIN: &str = "base:vehicle_fin";
    pub const BURNER: &str = "base:vehicle_burner";
    pub const GYRO: &str = "base:vehicle_gyro";
    pub use super::CORE;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_plan_is_one_piece_with_one_seat() {
        for id in PLANS {
            let p = plan(id).unwrap();
            assert_eq!(p.parts()[CORE], 1, "{id}");
            assert_eq!(p.cells().map(|(c, _)| c[1]).min(), Some(0), "{id}");
            let mut seen = BTreeSet::from([p.core()]);
            let mut todo = vec![p.core()];
            while let Some(at) = todo.pop() {
                for n in around(at) {
                    let step = (0..3).filter(|i| n[*i] != at[*i]).count();
                    let cloth = |c: &Cell| p.0.get(c) == Some(&kit::CLOTH);
                    let joined = step == 1 || (step == 2 && cloth(&at) && cloth(&n));
                    if joined && p.0.contains_key(&n) && seen.insert(n) {
                        todo.push(n);
                    }
                }
            }
            assert_eq!(seen.len(), p.0.len(), "{id} 有散开的方块");
        }
    }

    fn around(c: Cell) -> impl Iterator<Item = Cell> {
        (0..27).map(move |i| [c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1])
    }

    #[test]
    fn plans_are_symmetric() {
        for id in PLANS {
            let p = plan(id).unwrap();
            for ([x, y, z], name) in p.cells() {
                assert_eq!(p.0.get(&[-x, y, z]), Some(&name), "{id} {x} {y} {z}");
            }
        }
    }

    #[test]
    fn items_lead_back_to_plans() {
        for id in PLANS {
            assert_eq!(plan_of(&item_of(id)), Some(id));
        }
        assert_eq!(plan_of("vehicle_kit_moon"), None);
        assert_eq!(plan_of("cart"), None);
        assert_eq!(plan("moon"), None);
    }
}
