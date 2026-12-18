use mw_diet::*;
use std::collections::BTreeSet;
const DATA: &str = include_str!("fixtures/dishes.json");

#[test]
fn names_and_normalized_keys_ignore_repeated_labels() {
    let d = DishData::from_json(DATA).unwrap();
    let x = &d.ingredients;
    let stew = &d.templates[0];
    let bread = &d.templates[1];
    let got = compose(stew, &[vec![&x[0], &x[0]], vec![&x[1]]]).unwrap();
    assert_eq!(got.name, "浆果炖肉");
    assert_eq!(got.base_satiety, 6);
    assert_eq!(got.categories, [Category::Produce, Category::MeatEgg]);
    assert_eq!(got.key, "stew:berry+meat_raw");
    assert_eq!(
        compose(stew, &[vec![&x[0]], vec![&x[1]]]).unwrap().key,
        got.key
    );
    let mixed = compose(stew, &[vec![&x[3], &x[0]], vec![&x[1]]]).unwrap();
    assert_eq!(mixed.name, "胡萝卜浆果炖肉");
    assert_ne!(mixed.key, got.key);
    assert_eq!(
        mixed.key,
        compose(stew, &[vec![&x[0], &x[3]], vec![&x[1]]])
            .unwrap()
            .key
    );
    let fried = compose(stew, &[vec![&x[3]], vec![&x[4]]]).unwrap();
    assert_eq!(
        (fried.name.as_str(), fried.base_satiety),
        ("胡萝卜炖鸡蛋", 3)
    );
    let plain = compose(bread, &[vec![&x[2]; 2], vec![]]).unwrap();
    assert_eq!((plain.name.as_str(), plain.base_satiety), ("烤饼", 4));
    assert_eq!(plain.categories, [Category::Grain]);
    let berry = compose(bread, &[vec![&x[2]; 2], vec![&x[0]]]).unwrap();
    assert_eq!((berry.name.as_str(), berry.base_satiety), ("浆果饼", 5));
    assert!(matches!(
        compose(bread, &[vec![&x[6]; 2], vec![]]),
        Err(ComposeError::NotFillable(_))
    ));
    assert!(matches!(
        compose(stew, &[vec![&x[0]], vec![&x[5]]]),
        Err(ComposeError::WrongCategory { slot: 1, .. })
    ));
    assert!(matches!(
        compose(stew, &[]),
        Err(ComposeError::SlotCount { slot: 0, .. })
    ));
    assert!(DishData::from_json(&DATA.replace("plant_protein", "meat_egg")).is_err());
    assert!(DishData::from_json(&DATA.replace("切", "磨")).is_err());
}

#[test]
fn cooking_processes_and_meal_class_precede_diet_adjustment() {
    let d = DishData::from_json(DATA).unwrap();
    let t = &d.templates[0];
    let mut have = BTreeSet::from(["切".to_owned()]);
    assert_eq!(missing_processes(t, &have), ["煮"]);
    let electric = PROVIDES
        .iter()
        .find(|v| v.0 == "base:stove_electric_t1")
        .unwrap()
        .1;
    have.extend(electric.iter().map(|s| s.to_string()));
    assert!(missing_processes(t, &have).is_empty());
    have.remove("切");
    assert_eq!(missing_processes(t, &have), ["切"]);
    let strict = Intensity::Strict.preset();
    assert_eq!(
        [6, 4, 1, 0].map(|n| effective_satiety(n, &strict)),
        [4, 3, 1, 0]
    );
    assert_eq!(
        [2, 3, 6, 10].map(meal_class),
        [
            (MealClass::Snack, 800),
            (MealClass::Light, 1200),
            (MealClass::Meal, 1600),
            (MealClass::Feast, 2400)
        ]
    );
}
