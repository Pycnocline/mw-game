//! prepare 玩家 菜品依配方扣料并把成菜放入随身包，consume 玩家 菜品实际消费一份。
//! 原有 cook 和 eat 命令仍用于由可信宿主管理成菜的玩法。
use crate::{menu::menu, DietSystem, DishCooked, MealEaten};
use mw_diet::{effective_satiety, plan, try_apply};
pub(super) fn serve(
    sys: &mut DietSystem,
    player: u32,
    key: &str,
    prepare: bool,
) -> Result<Vec<u8>, String> {
    let (dish, need) = menu().get(key).ok_or("菜品不存在")?;
    let m = sys.players.get_mut(&player).ok_or("玩家不存在")?;
    let result = if prepare {
        let n = m
            .bag
            .get(key)
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("成菜数量溢出")?;
        let order = plan(&sys.kitchen, &m.bag, need).map_err(|e| format!("厨房缺少 {e:?}"))?;
        if !try_apply(&mut sys.kitchen, &mut m.bag, &order) {
            return Err("配料已变更".into());
        }
        m.bag.retain(|_, n| *n > 0);
        m.bag.insert(key.into(), n);
        let items_used = order.takes.iter().map(|(_, _, n)| *n).sum();
        sys.total_cooked = sys.total_cooked.checked_add(1).ok_or("烹调次数溢出")?;
        sys.queued_cooked.push(DishCooked {
            player,
            water_micro: order.water_micro,
            items_used,
        });
        items_used
    } else {
        let n = m.bag.get_mut(key).filter(|n| **n > 0).ok_or("没有该成菜")?;
        if !m.diet.eat(&dish.key, dish.base_satiety, &dish.categories) {
            return Err("饱腹已满".into());
        }
        *n -= 1;
        if *n == 0 {
            m.bag.remove(key);
        }
        let eff = effective_satiety(dish.base_satiety, &sys.intensity.preset());
        sys.total_meals_eaten = sys.total_meals_eaten.checked_add(1).ok_or("进食次数溢出")?;
        sys.queued_meals.push(MealEaten {
            player,
            dish_key: dish.key.clone(),
            effective_satiety: eff,
            variety_tier: m.diet.variety.tier(),
        });
        eff
    };
    sys.dirty = true;
    Ok(result.to_le_bytes().to_vec())
}
