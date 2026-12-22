//! 远行舱：搭法、能去哪里、烧多少燃料。
//!
//! 远行舱是用部件搭起来的：3×3 的坪，正中是控制台，头顶舱体和舱鼻，四角两层燃料罐。
//! 控制台以外的部件不区分朝向。舱级、区域通行和航段燃料沿用 `mw_gates` 的规则。

use mw_gates::world_region_access::{region_clearance, round_trip_fuel};

/// 发射坪。
pub const PAD: &str = "base:voyage_pad";
/// 二级远行舱控制台：右键起航。
pub const CONSOLE: &str = "base:voyage_console";
/// 燃料罐。
pub const TANK: &str = "base:voyage_tank";
/// 舱体。
pub const HULL: &str = "base:voyage_hull";
/// 舱鼻。
pub const NOSE: &str = "base:voyage_nose";
/// 外域的返航信标：系统放下，挖不掉，右键回家。
pub const BEACON: &str = "base:voyage_beacon";

/// 一种远行舱。以后加深外域的三级舱，只要在 [`SHIPS`] 里加一行并登记它的控制台。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ship {
    /// 控制台方块名。
    pub console: &'static str,
    /// 舱级，决定能去通行等级多高的区域。
    pub level: u8,
    /// 目的区域名（`mw_gates` 的区域表）。
    pub region: &'static str,
    /// 目的维度。
    pub dimension: &'static str,
    /// 那里的货运发射台运回来的矿。
    pub ore: &'static str,
}

/// 全部舱型。
pub const SHIPS: [Ship; 1] = [Ship {
    console: CONSOLE,
    level: 2,
    region: "far",
    dimension: crate::far::FAR_DIMENSION,
    ore: "ore_tungsten",
}];

impl Ship {
    /// 控制台对应的舱型。
    pub fn of_console(name: &str) -> Option<Ship> {
        SHIPS.into_iter().find(|s| s.console == name)
    }

    /// 去这个目的地的航段数，等于目的区域的通行等级。
    pub fn segments(&self) -> u32 {
        region_clearance(self.region).map_or(0, |c| u32::from(c.0))
    }

    /// 往返一趟（不带货）的燃料份数，出发时一次付清，返航不再收。
    pub fn fuel(&self) -> u64 {
        let (out, back) = round_trip_fuel(self.segments(), 0);
        out + back
    }
}

/// 部件相对控制台的位置。
pub fn layout() -> Vec<([i32; 3], &'static str)> {
    let mut parts = Vec::new();
    for x in -1..=1 {
        for z in -1..=1 {
            parts.push(([x, -1, z], PAD));
        }
    }
    for x in [-1, 1] {
        for z in [-1, 1] {
            parts.push(([x, 0, z], TANK));
            parts.push(([x, 1, z], TANK));
        }
    }
    parts.push(([0, 1, 0], HULL));
    parts.push(([0, 2, 0], NOSE));
    parts
}

/// 还差哪些部件、各差几个。`has(偏移, 名称)` 回答那一格是不是这种方块。空表示搭好了。
pub fn missing(
    parts: Vec<([i32; 3], &'static str)>,
    has: impl Fn([i32; 3], &str) -> bool,
) -> Vec<(&'static str, usize)> {
    let mut gaps: Vec<(&'static str, usize)> = Vec::new();
    for (at, name) in parts {
        if has(at, name) {
            continue;
        }
        match gaps.iter_mut().find(|g| g.0 == name) {
            Some(g) => g.1 += 1,
            None => gaps.push((name, 1)),
        }
    }
    gaps
}

/// 凑 `need` 份燃料：焦炭每个 2 份、煤每个 1 份，先用焦炭。返回 (焦炭, 煤)，不够返回 `None`。
pub fn pay(need: u64, coke: u32, coal: u32) -> Option<(u32, u32)> {
    let use_coke = u64::from(coke).min(need / 2);
    let mut rest = need - use_coke * 2;
    let use_coal = u64::from(coal).min(rest);
    rest -= use_coal;
    // 煤不够补零头时多烧一个焦炭。
    let extra = u64::from(rest > 0 && u64::from(coke) > use_coke && rest <= 2);
    if rest > extra * 2 {
        return None;
    }
    Some(((use_coke + extra) as u32, use_coal as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_has_sixteen_parts_and_leaves_the_console_faces_open() {
        let parts = layout();
        assert_eq!(parts.len(), 9 + 8 + 2);
        for side in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            assert!(parts.iter().all(|p| p.0 != side));
        }
        let gaps = missing(layout(), |_, name| name != TANK);
        assert_eq!(gaps, [(TANK, 8)]);
    }

    /// 设计：远外域 2 个航段，空载每航段 40 份，往返 160 份。
    #[test]
    fn far_round_trip_costs_one_hundred_sixty() {
        let ship = Ship::of_console(CONSOLE).unwrap();
        assert_eq!(ship.fuel(), 160);
        assert!(
            mw_gates::world_region_access::try_travel(ship.level, ship.region)
                .unwrap()
                .is_ok()
        );
    }

    #[test]
    fn coke_first_then_coal() {
        assert_eq!(pay(160, 100, 0), Some((80, 0)));
        assert_eq!(pay(160, 10, 200), Some((10, 140)));
        assert_eq!(pay(5, 3, 0), Some((3, 0)));
        assert_eq!(pay(160, 79, 1), None);
    }
}
