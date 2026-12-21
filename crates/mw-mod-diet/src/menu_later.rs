//! 后期菜肴（`bio-cls-dish-later-1..3`）并入菜单：配料、工序与加水量取自规则库的配方表。
//!
//! 每道菜的饱足、类别与多样性键由规则库 `cook` 合成；这里只把配方转成扣料需求。
//! 与前期菜单同键的条目保持原样，不被覆盖。
use crate::menu::Menu;
use mw_diet::Need;

/// 配方带水时每份菜的取水量（微单位），暂定，待厨房水量设计后统一调整。
pub(crate) const PROVISIONAL_WATER_MICRO: u32 = 1000;

macro_rules! add_group {
    ($menu:expr, $m:ident) => {
        for r in mw_diet::$m::RECIPES {
            if $menu.contains_key(r.id) {
                continue;
            }
            let dish = mw_diet::$m::cook(r.id).expect("登记配方的食材齐全");
            let need = Need {
                items: r
                    .parts
                    .iter()
                    .map(|&(id, n)| (id.to_owned(), u32::from(n)))
                    .collect(),
                processes: r.processes.iter().map(|p| (*p).to_owned()).collect(),
                water_micro: if r.water { PROVISIONAL_WATER_MICRO } else { 0 },
            };
            $menu.insert(r.id.to_owned(), (dish, need));
        }
    };
}

/// 把三组后期菜肴追加进菜单。
pub(crate) fn add_later(menu: &mut Menu) {
    add_group!(menu, bio_cls_dish_later_1);
    add_group!(menu, bio_cls_dish_later_2);
    add_group!(menu, bio_cls_dish_later_3);
}

#[cfg(test)]
mod tests {
    use crate::menu::menu;

    /// 数量取自三个分片目录的菜肴条目数（30 + 30 + 25），不取自实现。
    #[test]
    fn later_dishes_all_in_menu() {
        let sets: [(&[mw_diet::bio_cls_dish_later_1::Recipe], usize); 1] =
            [(mw_diet::bio_cls_dish_later_1::RECIPES, 30)];
        assert_eq!(sets[0].0.len(), sets[0].1);
        assert_eq!(mw_diet::bio_cls_dish_later_2::RECIPES.len(), 30);
        assert_eq!(mw_diet::bio_cls_dish_later_3::RECIPES.len(), 25);
        let ids = mw_diet::bio_cls_dish_later_1::RECIPES
            .iter()
            .map(|r| r.id)
            .chain(mw_diet::bio_cls_dish_later_2::RECIPES.iter().map(|r| r.id))
            .chain(mw_diet::bio_cls_dish_later_3::RECIPES.iter().map(|r| r.id));
        for id in ids {
            assert!(menu().contains_key(id), "{id} 不在菜单里");
        }
    }

    #[test]
    fn tea_needs_water_and_boil() {
        let (_, need) = &menu()["base:dish_infuse_tea"];
        assert_eq!(need.items, vec![("base:tea_dried".to_owned(), 1)]);
        assert_eq!(need.processes, vec!["煮".to_owned()]);
        assert_eq!(need.water_micro, super::PROVISIONAL_WATER_MICRO);
        let (_, cocoa) = &menu()["base:dish_infuse_cocoa"];
        assert_eq!(cocoa.water_micro, 0);
    }
}
