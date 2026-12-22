//! 从世界里挖得到的原料出发，逐档确认组件和加工机造得出来；断链就失败。

use std::collections::BTreeSet;

/// 世界里直接挖得到、砍得到的原料。
const RAW: &str = "log cobble sand coal stone glass copper_ore iron_ore tin_ore zinc_ore \
                   nickel_ore quartz ore_sulfur clay grass \
                   vault_ore_resonite vault_ore_resonite_charged";

/// 组件已经能在生存里造出来的最高档。给更高档补上材料来源后把它调大。
const REACHABLE_TIER: u8 = 5;

/// 连同流体配方一起推到不动点，返回拿得到的物品键。
fn reachable() -> BTreeSet<String> {
    reachable_with(|_| true)
}

/// 同 [`reachable`]，但只用 `allowed` 准许的工位（手工和工作台总是准许）。
fn reachable_with(allowed: impl Fn(&str) -> bool) -> BTreeSet<String> {
    reach(&[], allowed)
}

/// 另外白给 `extra` 里的原料，用来核对还没接上来源的那几档。
fn reach(extra: &[&str], allowed: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let (items, recipes) = mw_content::default_items().unwrap();
    let book = mw_content::station_book().unwrap();
    let mut have: BTreeSet<_> = RAW
        .split_whitespace()
        .chain(extra.iter().copied())
        .map(|k| items.id(k).unwrap_or_else(|| panic!("没有原料 {k}")))
        .collect();
    let mut fluids: BTreeSet<&str> = BTreeSet::from(["water"]);
    loop {
        let before = (have.len(), fluids.len());
        for r in book.fluids() {
            let has = |k: &str| items.id(k).is_some_and(|i| have.contains(&i));
            if allowed(&r.station)
                && has(&r.station)
                && r.items_in.iter().all(|(k, _)| has(k))
                && r.fluids_in.iter().all(|(f, _)| fluids.contains(f.as_str()))
            {
                fluids.extend(r.fluids_out.iter().map(|(f, _)| f.as_str()));
                have.extend(r.items_out.iter().filter_map(|(k, _)| items.id(k)));
            }
        }
        for r in recipes.all() {
            let station_ok = matches!(r.station.as_str(), "hand" | "workbench")
                || (allowed(&r.station) && items.id(&r.station).is_some_and(|s| have.contains(&s)));
            if station_ok && r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if (have.len(), fluids.len()) == before {
            break;
        }
    }
    have.into_iter().map(|i| items.get(i).key.clone()).collect()
}

#[test]
fn components_are_reachable_up_to_the_supported_tier() {
    let have = reachable();
    let missing: Vec<String> = ["casing", "control_board", "drive", "actuator"]
        .iter()
        .flat_map(|f| (1..=REACHABLE_TIER).map(move |t| format!("{f}_t{t}")))
        .filter(|k| !have.contains(k))
        .collect();
    assert!(missing.is_empty(), "从原料够不到的组件：{missing:?}");
}

#[test]
fn processors_that_need_casings_stay_reachable() {
    let have = reachable();
    for k in [
        "crusher_t2",
        "crusher_t3",
        "crusher_t4",
        "press_t3",
        "assembler_t4",
        "crusher_t5",
    ] {
        assert!(have.contains(k), "从原料够不到 {k}");
    }
}

#[test]
fn upgrades_need_a_casing_of_their_own_tier_except_power() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let uses_casing = |out: &str, casing: &str| {
        let id = items.id(out).unwrap();
        recipes.all().iter().any(|r| {
            r.output.item == id
                && r.ingredients()
                    .iter()
                    .any(|s| items.get(s.item).key == casing)
        })
    };
    assert!(uses_casing("crusher_t2", "casing_t2"));
    assert!(uses_casing("crusher_t3", "casing_t3"));
    assert!(uses_casing("crusher_t4", "casing_t4"));
    assert!(uses_casing("crusher_t5", "casing_t5"));
    for out in ["solar_panel_t2", "battery_t2", "melter_t2", "caster_t2"] {
        assert!(!uses_casing(out, "casing_t2"), "{out}");
    }
}

#[test]
fn every_shell_item_is_reachable_from_raw_resources() {
    let have = reachable();
    let missing: Vec<_> = mw_content::shard_blocks::shell_blocks()
        .unwrap()
        .into_iter()
        .filter(|s| s.key != "creative_source" && !have.contains(&s.key))
        .map(|s| s.key)
        .collect();
    assert!(missing.is_empty(), "从原料够不到的机器壳：{missing:?}");
}

#[test]
fn aluminum_titanium_and_silicon_have_a_survival_source() {
    let have = reachable();
    for k in [
        "ingot_aluminum",
        "plate_aluminum",
        "ingot_titanium",
        "plate_titanium",
        "boule_silicon",
    ] {
        assert!(have.contains(k), "从原料够不到 {k}");
    }
}

#[test]
fn the_sixth_tier_only_waits_for_tungsten() {
    assert!(!reachable().contains("casing_t6"));
    assert!(reach(&["ingot_tungsten"], |_| true).contains("casing_t6"));
}

#[test]
fn solar_panels_wait_for_silicon_and_aluminum() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let inputs = |out: &str| -> Vec<BTreeSet<String>> {
        let id = items.id(out).unwrap();
        recipes
            .makers(id)
            .iter()
            .map(|r| {
                r.ingredients()
                    .iter()
                    .map(|s| items.get(s.item).key.clone())
                    .collect()
            })
            .collect()
    };
    let slice = inputs("solar_crystal_slice");
    assert!(!slice.is_empty() && slice.iter().all(|i| i.contains("boule_silicon")));
    let panel = inputs("solar_panel_t1");
    assert!(!panel.is_empty() && panel.iter().all(|i| i.contains("plate_aluminum")));
    assert!(reachable().contains("solar_panel_t1"));
}

/// 炼铝之前就要用到的东西不能反过来要铝；电气时代的器件不能用铁顶替。
#[test]
fn electric_parts_wait_for_aluminum_but_the_way_to_it_does_not() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let uses = |out: &str, part: &str| {
        let makers = recipes.makers(items.id(out).unwrap());
        assert!(!makers.is_empty(), "{out} 没有配方");
        makers.iter().all(|r| {
            r.ingredients()
                .iter()
                .any(|s| items.get(s.item).key == part)
        })
    };
    for k in [
        "battery",
        "grid_switch",
        "grid_meter",
        "charge_priority_controller",
        "transformer_t4",
    ] {
        assert!(uses(k, "plate_aluminum"), "{k} 应当用铝");
    }
    for k in ["transformer_t2", "transformer_t3", "electrolyzer_t3"] {
        assert!(!uses(k, "plate_aluminum"), "{k} 在炼铝之前就要用");
    }
}

/// 早期机器靠联动件，不用继电器。
#[test]
fn early_machines_use_linkages_instead_of_relays() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for k in [
        "press",
        "crusher",
        "assembler",
        "lathe_t1",
        "wire_drawer_t1",
        "former_t1",
        "press_t2",
        "press_t3",
        "crusher_t3",
    ] {
        for r in recipes.makers(items.id(k).unwrap()) {
            assert!(
                r.ingredients()
                    .iter()
                    .all(|s| items.get(s.item).key != "circuit"),
                "{} 还在用继电器",
                r.id
            );
        }
    }
}

/// 机器壳用自己时代的金属：早的不能要后面的料，晚的不能还用铁。
#[test]
fn shells_are_built_from_the_metal_of_their_era() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let plate = |out: &str| -> String {
        let r = recipes.get(&format!("shardm_shell_{out}")).unwrap();
        r.ingredients()
            .iter()
            .map(|s| items.get(s.item).key.clone())
            .find(|k| k.contains("plate"))
            .unwrap()
    };
    for (k, want) in [
        ("smelter_controller_t3", "iron_plate"),
        ("electrolyzer_t3", "iron_plate"),
        ("transformer_t3", "iron_plate"),
        ("centrifuge_t2", "plate_aluminum"),
        ("gas_generator_t1", "plate_aluminum"),
        ("electrolyzer_t4", "plate_aluminum"),
        ("fission_core_controller_t3", "plate_titanium"),
        ("culture_controller_t2", "plate_titanium"),
        ("chem_controller_t5", "plate_titanium"),
        ("wafer_stepper_t5", "plate_titanium"),
    ] {
        assert_eq!(plate(k), want, "{k}");
    }
}

/// 库网从信息时代起：硅片只能由硅晶锭来，而且整条线从矿石开始能走通（压印机不能先要自己压的东西）。
#[test]
fn vault_network_waits_for_silicon_and_can_be_started() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let makers = recipes.makers(items.id("vault_silicon").unwrap());
    assert_eq!(makers.len(), 1);
    assert_eq!(
        items.get(makers[0].ingredients()[0].item).key,
        "boule_silicon"
    );
    let have = reachable();
    for k in [
        "vault_stamper",
        "vault_proc_path",
        "vault_proc_orch",
        "vault_term",
        "vault_term_craft",
        "vault_disk_4",
        "vault_assembler",
    ] {
        assert!(have.contains(k), "从原料够不到 {k}");
    }
}

/// 开局不靠发电机：水车只用手和熔炉就能做，一档机器靠它带动就能炼出黄铜，再做第一台发电机。
#[test]
fn wheels_come_first_and_the_generator_waits_for_brass() {
    let by_hand = reachable_with(|s| s == "furnace");
    for k in [
        "waterwheel_t0",
        "wind_hub",
        "drive_shaft",
        "press",
        "assembler",
    ] {
        assert!(by_hand.contains(k), "没有动力时做不出 {k}");
    }
    assert!(!by_hand.contains("generator"), "发电机不该在黄铜之前");
    // 直接带动只够一档机器。
    let driven = ["furnace", "press", "assembler", "alloyer_t1"];
    let have = reachable_with(|s| driven.contains(&s));
    for k in ["waterwheel_t1", "plate_brass", "generator"] {
        assert!(have.contains(k), "只靠水车带动做不出 {k}");
    }
    let (items, recipes) = mw_content::default_items().unwrap();
    for r in recipes.makers(items.id("generator").unwrap()) {
        assert!(
            r.ingredients()
                .iter()
                .any(|s| items.get(s.item).key == "plate_brass"),
            "{}",
            r.id
        );
    }
}
