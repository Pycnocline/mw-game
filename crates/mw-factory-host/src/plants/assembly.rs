//! 总装工位的用料：从载具图纸现算，图纸改了各厂自动跟着变。

use std::collections::BTreeMap;

/// 图纸上每这么多格结构方块合一段厂里做的车身或船体，零头进一。
const CELLS_PER_SECTION: u32 = 8;

/// 一道工序用图纸上的哪些东西。
#[derive(Clone, Copy)]
pub(super) enum Uses {
    /// 整台：结构换成这种段件，再加全部部件。
    Whole(&'static str),
    /// 只用结构，换成这种段件。
    Hull(&'static str),
    /// 只用部件：玻璃、发动机、核心等。
    Fittings,
}

impl Uses {
    /// 照图纸做一台要的料，按名字排；没有这张图纸返回 `None`。
    pub(super) fn goods(self, vehicle: &str) -> Option<Vec<(&'static str, u32)>> {
        let mut fittings = BTreeMap::new();
        let mut structure = 0;
        for (block, n) in mw_vehicle_plan::plan(vehicle)?.parts() {
            let key = block.strip_prefix("base:").unwrap_or(block);
            if key == "glass" || key.starts_with("vehicle_") {
                fittings.insert(key, n);
            } else {
                structure += n;
            }
        }
        let sections = structure.div_ceil(CELLS_PER_SECTION);
        let mut goods = match self {
            Uses::Hull(_) => BTreeMap::new(),
            Uses::Whole(_) | Uses::Fittings => fittings,
        };
        if let Uses::Whole(section) | Uses::Hull(section) = self {
            goods.insert(section, sections);
        }
        Some(goods.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::Uses;

    /// 手算：小车图纸 33 木板、35 铁块、52 铜块，合 120 格，15 段；其余照件数。
    #[test]
    fn a_whole_car_is_sections_and_parts() {
        let car = [
            ("body_painted", 15),
            ("glass", 6),
            ("vehicle_core", 1),
            ("vehicle_engine", 3),
            ("vehicle_wheel", 4),
        ];
        assert_eq!(Uses::Whole("body_painted").goods("car").unwrap(), car);
        assert_eq!(Uses::Fittings.goods("no_such"), None);
    }

    /// 手算：船图纸 159 木板、30 铁块、25 铜块，合 214 格，27 段。
    #[test]
    fn a_boat_splits_into_hull_and_fittings() {
        let hull = Uses::Hull("hull_painted").goods("boat").unwrap();
        assert_eq!(hull, [("hull_painted", 27)]);
        let fittings = [
            ("vehicle_core", 1),
            ("vehicle_engine", 6),
            ("vehicle_fin", 2),
            ("vehicle_propeller", 1),
        ];
        assert_eq!(Uses::Fittings.goods("boat").unwrap(), fittings);
    }
}
