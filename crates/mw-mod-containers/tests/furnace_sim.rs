//! 熔炉：创建意图、暂存差量编码与共用熔炼规则（与步长无关）。

mod common;

use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use mw_mod_containers::{
    commit, step_furnace, Burn, Containers, ContainersDomain, ContainersStage, Intent, Kind, Write,
    FURNACE_SLOTS,
};
use mw_runtime::action::{Domain, Reject, Stage};
use std::sync::Arc;

const ITEMS: &str = r#"{"items":[
  {"key":"iron_ore","name":"矿","category":"material","max_stack":64},
  {"key":"iron_ingot","name":"锭","category":"material","max_stack":64},
  {"key":"coal","name":"煤","category":"material","max_stack":64}
]}"#;
const RECIPES: &str = r#"{"recipes":[{"id":"smelt_iron","station":"furnace",
  "inputs":[{"item":"iron_ore","count":1}],"time_ms":4000,"energy":0,
  "output":{"item":"iron_ingot","count":1}}]}"#;

fn world() -> (Arc<ItemRegistry>, RecipeRegistry) {
    let items = Arc::new(ItemRegistry::from_json(ITEMS).unwrap());
    let recipes = RecipeRegistry::from_json(&items, RECIPES).unwrap();
    (items, recipes)
}

fn furnace_with(items: &ItemRegistry, ore: u32, coal: u32) -> [Option<ItemStack>; FURNACE_SLOTS] {
    let stack = |name: &str, n| Some(ItemStack::new(items.id(name).unwrap(), n));
    [stack("iron_ore", ore), None, stack("coal", coal), None]
}

#[test]
fn create_furnace_commits_four_empty_slots_with_an_empty_burn() {
    let (items, _) = world();
    let mut c = Containers::new(items);
    let intent = Intent::Create {
        pos: [1, 2, 3],
        kind: Kind::Furnace,
        slots: FURNACE_SLOTS as u32,
    };
    let checked = ContainersDomain::check(&c, &intent).unwrap();
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&c, &mut stage, &checked.plan).unwrap();
    assert!(matches!(stage.write([1, 2, 3]), Some(Write::Furnace(s)) if s.len() == 4));
    let bytes = stage.encode();
    assert_eq!(ContainersStage::decode(&bytes).unwrap(), stage);
    commit(&mut c, stage, 0);
    let furnace = c.get([1, 2, 3]).unwrap();
    assert!(furnace.is_furnace());
    assert_eq!(furnace.slots().len(), 4);
    assert_eq!(furnace.burn(), Some(&Burn::default()));
    let bad = Intent::Create {
        pos: [9, 9, 9],
        kind: Kind::Furnace,
        slots: 27,
    };
    assert!(matches!(
        ContainersDomain::check(&c, &bad),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn smelting_follows_game_time_and_does_not_depend_on_step_size() {
    let (items, recipes) = world();
    let run = |steps: &[u64]| {
        let mut slots = furnace_with(&items, 2, 1);
        let mut burn = Burn::default();
        for &dt in steps {
            step_furnace(&mut slots, &mut burn, &items, &recipes, dt);
        }
        (slots, burn)
    };
    let whole = run(&[6000]);
    let pieces = run(&[1; 6000]);
    let coarse = run(&[1500, 2500, 100, 1900]);
    assert_eq!(whole, pieces);
    assert_eq!(whole, coarse);
    let (slots, burn) = whole;
    // 6 秒：第一块（4 秒）已出，第二块进度 2 秒，煤烧掉一份 32 秒还剩 26 秒。
    assert_eq!(slots[0].map(|s| s.count), Some(1));
    assert_eq!(slots[3].map(|s| s.count), Some(1));
    assert_eq!((burn.progress_ms, burn.fuel_left_ms), (2000, 26_000));
}

#[test]
fn no_fuel_means_no_progress_and_a_full_output_blocks_smelting() {
    let (items, recipes) = world();
    let mut slots = furnace_with(&items, 1, 0);
    let mut burn = Burn::default();
    assert!(!step_furnace(
        &mut slots, &mut burn, &items, &recipes, 10_000
    ));
    assert_eq!(burn, Burn::default());
    let mut slots = furnace_with(&items, 1, 1);
    slots[3] = Some(ItemStack::new(items.id("iron_ingot").unwrap(), 64));
    assert!(!step_furnace(
        &mut slots, &mut burn, &items, &recipes, 10_000
    ));
    assert_eq!(slots[0].map(|s| s.count), Some(1), "成品格满了不熔");
}
