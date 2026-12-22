//! 换算抽屉：铁锭与铁块共用一个总量（按锭计），玩家看到小件、大件两格。期望值手算。

mod common;

use common::{run, POS};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_containers::{
    commit, drawer_spec, pairs, shown, Containers, ContainersStage, Dir, Intent,
};
use mw_runtime::action::{Reject, ResKey, Stage};
use std::sync::Arc;

fn world() -> Containers {
    let items = Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
            {"key":"ingot","name":"锭","category":"material","max_stack":64},
            {"key":"block","name":"块","category":"material","max_stack":64},
            {"key":"sand","name":"沙","category":"material","max_stack":64}
        ]}"#,
        )
        .unwrap(),
    );
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes":[
        {"id":"pack","station":"workbench","shape":["III","III","III"],"key":{"I":"ingot"},
         "output":{"item":"block","count":1}},
        {"id":"unpack","station":"hand","shapeless":["block"],"output":{"item":"ingot","count":9}}
    ]}"#,
    )
    .unwrap();
    let mut c = Containers::new(items);
    c.set_pairs(pairs(&recipes));
    let mut stage = ContainersStage::default();
    stage.create_drawer(POS, drawer_spec("base:drawer_convert").unwrap());
    // 经交接差量编码一遍，容量与换算标记不能丢。
    let stage = ContainersStage::decode(&stage.encode()).unwrap();
    commit(&mut c, stage, 0);
    c
}

fn transfer(slot: u32, item: &str, count: u32, dir: Dir) -> Intent {
    Intent::Transfer {
        pos: POS,
        slot,
        count,
        dir,
        key: ResKey::plain(item),
        expect: None,
    }
}

fn view(c: &Containers) -> Vec<Option<(String, u32)>> {
    shown(c.get(POS).unwrap(), Some(c.pairs()))
        .into_iter()
        .map(|s| s.map(|(k, n)| (k.item, n)))
        .collect()
}

fn row(item: &str, n: u32) -> Option<(String, u32)> {
    Some((item.to_owned(), n))
}

#[test]
fn both_forms_share_one_total() {
    let mut c = world();
    // 放 10 块到小件格：归大件格，折成 90 锭。
    run(&mut c, &transfer(0, "block", 10, Dir::FromPlayer)).unwrap();
    assert_eq!(view(&c), [row("ingot", 90), row("block", 10)]);
    // 再放 5 锭到大件格：归小件格，共 95 锭 = 10 整块余 5。
    run(&mut c, &transfer(1, "ingot", 5, Dir::FromPlayer)).unwrap();
    assert_eq!(view(&c), [row("ingot", 95), row("block", 10)]);
    // 取 3 块、4 锭：95 - 27 - 4 = 64。
    run(&mut c, &transfer(1, "block", 3, Dir::ToPlayer)).unwrap();
    run(&mut c, &transfer(0, "ingot", 4, Dir::ToPlayer)).unwrap();
    assert_eq!(view(&c), [row("ingot", 64), row("block", 7)]);
    // 别的东西两格都放不进。
    for slot in 0..2 {
        assert!(run(&mut c, &transfer(slot, "sand", 1, Dir::FromPlayer)).is_err());
    }
    // 换算标记与容量经存档字节保留。
    let back = Containers::decode(&c.encode().unwrap(), c.items().clone()).unwrap();
    let chest = back.get(POS).unwrap();
    assert!(chest.converting());
    assert_eq!(chest.slot_cap(), Some(2304));
}

#[test]
fn capacity_is_counted_in_small_items() {
    let mut c = world();
    // 2304 锭 = 256 块整。
    run(&mut c, &transfer(0, "block", 255, Dir::FromPlayer)).unwrap();
    run(&mut c, &transfer(0, "ingot", 1, Dir::FromPlayer)).unwrap();
    // 余量 2304 - 2295 - 1 = 8，不够一块。
    let full = run(&mut c, &transfer(1, "block", 1, Dir::FromPlayer));
    assert!(matches!(full, Err(Reject::NoSpace { .. })), "{full:?}");
    assert_eq!(view(&c)[0], row("ingot", 2296));
}
