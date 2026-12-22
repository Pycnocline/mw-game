//! 每样东西用自己时代的料：早的不要后面的料，晚的不拿前面的料顶替。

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
        ("pump_rig_t1", "plate_aluminum"),
        ("threshold_switch", "plate_aluminum"),
        ("cleanroom_panel", "plate_titanium"),
        ("fission_core_controller_t3", "plate_titanium"),
        ("culture_controller_t2", "plate_titanium"),
        ("chem_controller_t5", "plate_titanium"),
        ("wafer_stepper_t5", "plate_titanium"),
    ] {
        assert_eq!(plate(k), want, "{k}");
    }
}
