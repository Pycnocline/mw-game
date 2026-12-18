//! 饮食与厨房系统运行时命令解析与执行。

use crate::system::{DietSystem, DishCooked, MealEaten, Member};
use mw_diet::{plan, try_apply, Cabinet, Category, DietRules, Intensity, Need, Pos};
use std::collections::BTreeMap;

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

fn parse_cats(raw: &str) -> Result<Vec<Category>, String> {
    if raw == "none" {
        return Ok(Vec::new());
    }
    raw.split(',')
        .map(|s| match s {
            "grain" => Ok(Category::Grain),
            "produce" => Ok(Category::Produce),
            "meat_egg" => Ok(Category::MeatEgg),
            "dairy" => Ok(Category::Dairy),
            "plant_protein" => Ok(Category::PlantProtein),
            other => Err(format!("未知营养类别：{other}")),
        })
        .collect()
}

fn parse_pos(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<Pos, String> {
    Ok(Pos {
        x: next_num(parts, "x")?,
        y: next_num(parts, "y")?,
        z: next_num(parts, "z")?,
    })
}

fn exec_kitchen(
    sys: &mut DietSystem,
    op: &str,
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
) -> Result<Vec<u8>, String> {
    match op {
        "kitchen_water" => {
            let add: u32 = next_num(parts, "water_micro")?;
            ensure_end(parts)?;
            if add == 0 {
                return Err("加水量必须大于 0".into());
            }
            sys.kitchen.water_micro = sys.kitchen.water_micro.saturating_add(add);
            sys.dirty = true;
            Ok(sys.kitchen.water_micro.to_le_bytes().to_vec())
        }
        "kitchen_process" => {
            let proc_name = parts.next().ok_or("缺少厨房工序名称")?.to_string();
            ensure_end(parts)?;
            sys.kitchen.processes.insert(proc_name);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "cabinet_add" => {
            let pos = parse_pos(parts)?;
            let dist: u32 = next_num(parts, "dist")?;
            ensure_end(parts)?;
            if sys.kitchen.cabinets.iter().any(|c| c.pos == pos) {
                return Err("指定坐标已存在橱柜".into());
            }
            if sys.kitchen.cabinets.len() >= 32 {
                return Err("厨房橱柜数量已达上限".into());
            }
            sys.kitchen.cabinets.push(Cabinet::new(pos, dist));
            sys.dirty = true;
            Ok(Vec::new())
        }
        "cabinet_put" => {
            let pos = parse_pos(parts)?;
            let slot: usize = next_num(parts, "slot")?;
            let item = parts.next().ok_or("缺少食材名称")?.to_string();
            let count: u32 = next_num(parts, "count")?;
            ensure_end(parts)?;
            if count == 0 {
                return Err("放入食材数量必须大于 0".into());
            }
            let cab = sys
                .kitchen
                .cabinets
                .iter_mut()
                .find(|c| c.pos == pos)
                .ok_or("指定坐标没有橱柜")?;
            let entry = cab.slots.get_mut(slot).ok_or("橱柜槽位越界")?;
            match entry {
                Some((existing, n)) if *existing == item => *n = n.saturating_add(count),
                Some(_) => return Err("指定橱柜槽位已有其他食材".into()),
                None => *entry = Some((item, count)),
            }
            sys.dirty = true;
            Ok(Vec::new())
        }
        "cook" => {
            let player: u32 = next_num(parts, "player")?;
            let water_micro: u32 = next_num(parts, "water_micro")?;
            let procs_raw = parts.next().ok_or("缺少工序列表")?;
            let items_raw = parts.next().ok_or("缺少食材清单")?;
            ensure_end(parts)?;
            let processes = if procs_raw == "-" {
                Vec::new()
            } else {
                procs_raw.split(',').map(str::to_string).collect()
            };
            let mut items = Vec::new();
            if items_raw != "-" {
                for pair in items_raw.split(',') {
                    let (id, cnt_s) = pair.split_once('=').ok_or("食材清单项须为 item=count")?;
                    let cnt: u32 = cnt_s.parse().map_err(|_| "食材数量非法")?;
                    if id.is_empty() || cnt == 0 {
                        return Err("食材项非法或数量为 0".into());
                    }
                    items.push((id.to_string(), cnt));
                }
            }
            let pd = sys
                .players
                .get_mut(&player)
                .ok_or("指定玩家未加入饮食系统")?;
            let need = Need {
                items,
                processes,
                water_micro,
            };
            let chosen = plan(&sys.kitchen, &pd.bag, &need)
                .map_err(|short| format!("烹调材料或工序不足：{short:?}"))?;
            if !try_apply(&mut sys.kitchen, &mut pd.bag, &chosen) {
                return Err("厨房扣料提交失败".into());
            }
            let items_used: u32 = chosen
                .takes
                .iter()
                .map(|(_, _, n)| *n)
                .fold(0u32, u32::saturating_add);
            sys.total_cooked += 1;
            sys.dirty = true;
            sys.queued_cooked.push(DishCooked {
                player,
                water_micro: chosen.water_micro,
                items_used,
            });
            Ok(items_used.to_le_bytes().to_vec())
        }
        _ => unreachable!(),
    }
}

pub(crate) fn exec_cmd(
    sys: &mut DietSystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "饮食命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("饮食命令不能为空")?;
    if sys.players.is_empty() {
        sys.now_ms = sys.now_ms.max(now_ms);
    }
    match op {
        "intensity_set" => {
            let next = match parts.next().ok_or("缺少难度档位")? {
                "relaxed" => Intensity::Relaxed,
                "standard" => Intensity::Standard,
                "strict" => Intensity::Strict,
                other => return Err(format!("未知饥饿难度：{other}")),
            };
            ensure_end(&mut parts)?;
            if !sys.intensity.can_change_to(next) {
                return Err("只能下调饥饿难度，不能反向调高".into());
            }
            sys.intensity = next;
            for m in sys.players.values_mut() {
                m.diet.change_level(next, false);
            }
            sys.dirty = true;
            Ok(Vec::new())
        }
        "rules_set" => {
            let nut: u8 = next_num(&mut parts, "nutrients")?;
            let var: u8 = next_num(&mut parts, "variety")?;
            ensure_end(&mut parts)?;
            if nut > 1 || var > 1 {
                return Err("规则开关仅支持 0 或 1".into());
            }
            sys.rules = DietRules {
                nutrients: nut == 1,
                variety: var == 1,
            };
            sys.dirty = true;
            Ok(Vec::new())
        }
        "player_join" => {
            let player: u32 = next_num(&mut parts, "player")?;
            ensure_end(&mut parts)?;
            if sys.players.contains_key(&player) {
                return Err("该玩家已登记".into());
            }
            sys.players.insert(
                player,
                Member {
                    diet: crate::PlayerDiet::new(sys.intensity),
                    bag: BTreeMap::new(),
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        "bag_put" => {
            let player: u32 = next_num(&mut parts, "player")?;
            let item = parts.next().ok_or("缺少物品名称")?.to_string();
            let count: u32 = next_num(&mut parts, "count")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("放入背包数量必须大于 0".into());
            }
            let pd = sys
                .players
                .get_mut(&player)
                .ok_or("指定玩家未加入饮食系统")?;
            let entry = pd.bag.entry(item).or_insert(0);
            *entry = entry.saturating_add(count);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "prepare" | "consume" => {
            let player = next_num(&mut parts, "player")?;
            let key = parts.next().ok_or("缺少菜品标识")?;
            ensure_end(&mut parts)?;
            crate::meals::serve(sys, player, key, op == "prepare")
        }
        "eat" => {
            let player: u32 = next_num(&mut parts, "player")?;
            let dish_key = parts.next().ok_or("缺少菜品标识")?.to_string();
            let base_satiety: u32 = next_num(&mut parts, "satiety")?;
            let cats = parse_cats(parts.next().ok_or("缺少营养类别列表")?)?;
            ensure_end(&mut parts)?;
            let pd = sys
                .players
                .get_mut(&player)
                .ok_or("指定玩家未加入饮食系统")?;
            let eff = pd.diet.record(&dish_key, base_satiety, &cats);
            sys.total_meals_eaten += 1;
            sys.dirty = true;
            sys.queued_meals.push(MealEaten {
                player,
                dish_key,
                effective_satiety: eff,
                variety_tier: pd.diet.variety.tier(),
            });
            Ok(eff.to_le_bytes().to_vec())
        }
        "kitchen_water" | "kitchen_process" | "cabinet_add" | "cabinet_put" | "cook" => {
            exec_kitchen(sys, op, &mut parts)
        }
        _ => Err(format!("未知饮食命令：{op}")),
    }
}
