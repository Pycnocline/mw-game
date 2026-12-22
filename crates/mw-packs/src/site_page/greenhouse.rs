//! 温室站点页：选作物、播种、补给、模块、取种与杂交。

use super::farm::{act, text};
use super::{SiteAction, SitePage, SiteValue};
use mw_mod_farm::{zone_choices, GreenhouseView, GREENHOUSE_STATION_ID};

/// 种子库里这种作物性状总和最高的两粒，拼成杂交命令的参数。
fn parents(view: &GreenhouseView) -> Option<String> {
    let mut picked = Vec::new();
    let mut seeds: Vec<_> = view
        .farm
        .seeds
        .iter()
        .filter(|(k, _)| k.0 == view.choice)
        .collect();
    seeds.sort_by_key(|(k, _)| std::cmp::Reverse(u32::from(k.1) + u32::from(k.2) + u32::from(k.3)));
    for ((crop, g, f, r), n) in seeds {
        for _ in 0..(*n).min(2) {
            picked.push(format!("{crop} {g} {f} {r}"));
        }
        if picked.len() >= 2 {
            return Some(format!("{} {}", picked[0], picked[1]));
        }
    }
    None
}

/// 温度、湿度各加减一档的按钮；到上限的方向不给。
fn shifts(actions: &mut Vec<SiteAction>, (t, h): (i8, i8), limit: i8) {
    let steps = [
        ("warmer", t + 1, h),
        ("cooler", t - 1, h),
        ("wetter", t, h + 1),
        ("drier", t, h - 1),
    ];
    for (key, t, h) in steps {
        if t.abs() <= limit && h.abs() <= limit {
            let args = format!("{t} {h}");
            actions.push(act(key, GREENHOUSE_STATION_ID, "shift", args));
        }
    }
}

pub(super) fn page(view: &GreenhouseView) -> SitePage {
    let farm = &view.farm;
    let at = |key: &'static str, op: &'static str, args: String| -> SiteAction {
        act(key, GREENHOUSE_STATION_ID, op, args)
    };
    let slots = if farm.tier == 4 { 32 } else { 8 };
    let list = |items: Vec<String>| {
        if items.is_empty() {
            SiteValue::Key("empty".into())
        } else {
            text(items.join("，"))
        }
    };
    let choice = view.choice.strip_prefix("base:").unwrap_or(&view.choice);
    let rows = vec![
        (
            "farm_choice".into(),
            SiteValue::Key(choice.to_owned().into()),
        ),
        (
            "farm_slots".into(),
            text(format!("{} / {slots}", farm.slots.len())),
        ),
        (
            "farm_shift".into(),
            text(format!("{:+} / {:+}", farm.shift.0, farm.shift.1)),
        ),
        ("farm_fertilizer".into(), text(farm.stock.fertilizer)),
        ("farm_water_micro".into(), text(farm.stock.water_micro)),
        ("farm_warm".into(), text(farm.stock.warm_ml)),
        ("farm_power".into(), text(farm.power_w)),
        ("farm_growth_modules".into(), text(farm.modules.growth)),
        (
            "farm_outputs".into(),
            list(
                farm.outputs
                    .iter()
                    .map(|(id, n)| format!("{id} ×{n}"))
                    .collect(),
            ),
        ),
        (
            "farm_seeds".into(),
            list(
                farm.seeds
                    .iter()
                    .map(|((id, g, f, r), n)| format!("{id} {g}/{f}/{r} ×{n}"))
                    .collect(),
            ),
        ),
    ];
    let names = zone_choices(false);
    let next = names
        .iter()
        .position(|n| *n == view.choice)
        .map_or(0, |i| (i + 1) % names.len());
    let mut actions = vec![
        at("next_crop", "choose", names[next].clone()),
        at("plant", "plant", String::new()),
        at("fertilize", "supply", "4 0".into()),
        at("irrigate", "supply", "0 1000".into()),
        at("add_growth", "gh_module", "add growth".into()),
        at("remove_growth", "gh_module", "remove growth".into()),
        at("extract", "extract", view.choice.clone()),
    ];
    shifts(&mut actions, farm.shift, farm.tier as i8 - 2);
    if farm.tier == 4 {
        actions.push(if farm.modules.harvest {
            at("remove_harvest", "gh_module", "remove harvest".into())
        } else {
            at("add_harvest", "gh_module", "add harvest".into())
        });
    }
    if farm.seeds.keys().any(|k| k.0 == "base:crop_wheat") {
        actions.push(at("unbank", "unbank", String::new()));
    }
    // 存入走工厂的放入命令（扣背包），不是站点按钮。
    actions.push(at("put:seed_wheat:1", "", String::new()));
    if let Some(args) = parents(view) {
        actions.push(at("breed", "breed", args.clone()));
        actions.push(at("synth", "synth", args));
    }
    SitePage {
        kind: if farm.tier == 4 {
            "greenhouse_t4".into()
        } else {
            "greenhouse_t3".into()
        },
        rows,
        actions,
    }
}
