//! 饮食与厨房系统二进制存档编码与解码。

use crate::system::{DietSystem, DishCooked, MealEaten, Member};
use mw_diet::{DietRules, Hunger, Intensity, Kitchen, Nutrients, Variety};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

pub(crate) fn save_state(sys: &DietSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .bytes(&sys.intensity.encode())
        .bytes(&sys.rules.encode())
        .bytes(&sys.kitchen.encode())
        .u64(sys.total_meals_eaten)
        .u64(sys.total_cooked)
        .u32(u32::from(sys.dirty));

    w.u32(sys.players.len() as u32);
    for (&player, pd) in &sys.players {
        w.u32(player)
            .bytes(&pd.diet.hunger.encode())
            .bytes(&pd.diet.nutrients.encode())
            .bytes(&pd.diet.variety.encode())
            .u32(pd.bag.len() as u32);
        for (item, &cnt) in &pd.bag {
            w.str(item).u32(cnt);
        }
    }

    w.u32(sys.queued_meals.len() as u32);
    for ev in &sys.queued_meals {
        w.u32(ev.player)
            .str(&ev.dish_key)
            .u32(ev.effective_satiety)
            .u32(u32::from(ev.variety_tier));
    }

    w.u32(sys.queued_cooked.len() as u32);
    for ev in &sys.queued_cooked {
        w.u32(ev.player).u32(ev.water_micro).u32(ev.items_used);
    }
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<DietSystem, String> {
    if version != expected_version {
        return Err(format!("不支持的饮食系统版本 {version}"));
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let raw_intensity = Intensity::decode(r.bytes()?)?;
    let intensity = Intensity::Standard;
    let rules = DietRules::decode(r.bytes()?)?;
    let kitchen = Kitchen::decode(r.bytes()?)?;
    let total_meals_eaten = r.u64()?;
    let total_cooked = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("饮食存档脏标记非法".into());
    }

    let p_len = r.u32()? as usize;
    let mut players = BTreeMap::new();
    for _ in 0..p_len {
        let player = r.u32()?;
        let mut hunger = Hunger::decode(r.bytes()?)?;
        if raw_intensity == Intensity::Relaxed
            && hunger.bar == 0
            && hunger.saturation == 0
            && hunger.exhaustion() == 0
        {
            hunger = Hunger::full();
        }
        let nutrients = Nutrients::decode(r.bytes()?)?;
        let variety = Variety::decode(r.bytes()?)?;
        let bag_len = r.u32()? as usize;
        let mut bag = BTreeMap::new();
        for _ in 0..bag_len {
            let item = r.str()?.to_string();
            let cnt = r.u32()?;
            if cnt > 0 {
                bag.insert(item, cnt);
            }
        }
        players.insert(
            player,
            Member {
                diet: crate::PlayerDiet {
                    level: intensity,
                    hunger,
                    nutrients,
                    variety,
                },
                bag,
            },
        );
    }

    let m_len = r.u32()? as usize;
    let mut queued_meals = Vec::with_capacity(m_len.min(128));
    for _ in 0..m_len {
        let player = r.u32()?;
        let dish_key = r.str()?.to_string();
        let effective_satiety = r.u32()?;
        let tier = u8::try_from(r.u32()?).map_err(|_| "多样性档位溢出")?;
        queued_meals.push(MealEaten {
            player,
            dish_key,
            effective_satiety,
            variety_tier: tier,
        });
    }

    let c_len = r.u32()? as usize;
    let mut queued_cooked = Vec::with_capacity(c_len.min(128));
    for _ in 0..c_len {
        let player = r.u32()?;
        let water_micro = r.u32()?;
        let items_used = r.u32()?;
        queued_cooked.push(DishCooked {
            player,
            water_micro,
            items_used,
        });
    }
    if !r.is_empty() {
        return Err("饮食存档存在多余字节".into());
    }

    Ok(DietSystem {
        now_ms,
        intensity,
        rules,
        players,
        kitchen,
        total_meals_eaten,
        total_cooked,
        dirty: dirty_flag == 1,
        queued_meals,
        queued_cooked,
    })
}
