//! 熔炉段：放入规则、燃烧状态在转移后保留、清空，以及 `furnaces` v2 字节的读写。
//! 期望字节按格式说明手写，不取自被测实现的输出。

use mw_items::ItemRegistry;
use mw_mod_containers::{
    commit, Burn, Chest, Containers, ContainersDomain, ContainersStage, Dir, Intent,
};
use mw_runtime::action::{Domain, Reject, ResKey};
use std::sync::Arc;

const POS: [i32; 3] = [4, 5, 6];

fn items() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
            {"key":"coal","name":"煤","category":"material","max_stack":64},
            {"key":"iron_ore","name":"矿","category":"material","max_stack":64},
            {"key":"iron","name":"铁","category":"material","max_stack":64}
        ]}"#,
        )
        .unwrap(),
    )
}

fn burning() -> Burn {
    Burn {
        fuel_left_ms: 7_000,
        fuel_max_ms: 32_000,
        progress_ms: 1_500,
        duration_ms: 10_000,
        recipe: Some("smelt_iron".into()),
    }
}

fn world() -> Containers {
    let mut c = Containers::new(items());
    c.insert(POS, Chest::furnace(vec![None; 4], burning(), items()));
    c
}

fn put(slot: u32, key: &str) -> Intent {
    Intent::Transfer {
        pos: POS,
        slot,
        count: 1,
        dir: Dir::FromPlayer,
        key: ResKey::plain(key),
        expect: None,
    }
}

fn run(c: &mut Containers, intent: &Intent) -> Result<(), Reject> {
    let checked = ContainersDomain::check(&*c, intent)?;
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&*c, &mut stage, &checked.plan)?;
    commit(c, stage, 0);
    Ok(())
}

#[test]
fn slots_accept_only_what_they_are_for() {
    let mut c = world();
    assert!(run(&mut c, &put(0, "iron_ore")).is_ok());
    assert!(run(&mut c, &put(2, "coal")).is_ok());
    assert_eq!(
        run(&mut c, &put(2, "iron_ore")),
        Err(Reject::Invalid("该物品不是燃料"))
    );
    assert_eq!(
        run(&mut c, &put(3, "iron")),
        Err(Reject::Invalid("输出槽不接收放入"))
    );
    assert_eq!(
        run(&mut c, &put(4, "coal")),
        Err(Reject::Invalid("槽位越界"))
    );
}

#[test]
fn transfers_keep_the_burn_state_and_the_output_can_be_taken() {
    let mut c = world();
    c.insert(
        POS,
        Chest::furnace(
            vec![
                None,
                None,
                None,
                Some(mw_items::ItemStack::new(items().id("iron").unwrap(), 3)),
            ],
            burning(),
            items(),
        ),
    );
    let take = Intent::Transfer {
        pos: POS,
        slot: 3,
        count: 2,
        dir: Dir::ToPlayer,
        key: ResKey::plain("iron"),
        expect: None,
    };
    run(&mut c, &take).unwrap();
    let chest = c.get(POS).unwrap();
    assert_eq!(chest.slots()[3].unwrap().count, 1);
    assert_eq!(chest.burn(), Some(&burning()));
    assert_eq!(c.revision(POS), 1);
}

#[test]
fn clearing_a_furnace_hands_over_every_slot_and_removes_it() {
    let mut c = world();
    run(&mut c, &put(0, "iron_ore")).unwrap();
    run(&mut c, &put(2, "coal")).unwrap();
    let clear = Intent::Clear {
        pos: POS,
        expect: None,
    };
    let checked = ContainersDomain::check(&c, &clear).unwrap();
    let got: Vec<_> = checked
        .plan
        .contents()
        .iter()
        .map(|(i, k, n)| (*i, k.item.as_str(), *n))
        .collect();
    assert_eq!(got, vec![(0, "iron_ore", 1), (2, "coal", 1)]);
    run(&mut c, &clear).unwrap();
    assert!(c.get(POS).is_none());
}

#[test]
fn whole_batch_put_is_refused_by_a_furnace() {
    let c = world();
    let intent = Intent::Put {
        pos: POS,
        stacks: vec![(ResKey::plain("coal"), 1)],
        expect: None,
    };
    assert_eq!(
        ContainersDomain::check(&c, &intent).unwrap_err(),
        Reject::Invalid("熔炉不接收整批放入")
    );
}

/// 一条 v2 记录：坐标、四个时钟、配方名、四个槽。手写字节。
fn sample_bytes() -> Vec<u8> {
    let text = |out: &mut Vec<u8>, s: &str| {
        out.extend((s.len() as u16).to_le_bytes());
        out.extend(s.as_bytes());
    };
    let mut b = vec![2u8];
    b.extend(1u32.to_le_bytes());
    for v in POS {
        b.extend(v.to_le_bytes());
    }
    for t in [7_000u64, 32_000, 1_500, 10_000] {
        b.extend(t.to_le_bytes());
    }
    text(&mut b, "smelt_iron");
    // 槽 0：铁矿 5 个，无附加数据。
    text(&mut b, "iron_ore");
    b.extend(5u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    text(&mut b, "");
    // 槽 2：煤 9 个，无附加数据。
    text(&mut b, "coal");
    b.extend(9u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    text(&mut b, "");
    b
}

#[test]
fn v2_bytes_load_losslessly_and_rewrite_identically() {
    let bytes = sample_bytes();
    let mut c = Containers::new(items());
    c.decode_furnaces(&bytes).unwrap();
    let f = c.get(POS).unwrap();
    assert!(f.is_furnace());
    assert_eq!(f.burn(), Some(&burning()));
    assert_eq!(f.slots()[0].unwrap().count, 5);
    assert_eq!(f.slots()[2].unwrap().count, 9);
    assert_eq!(c.encode_furnaces().unwrap(), bytes);
    // 箱子的编码里没有熔炉。
    assert_eq!(c.encode().unwrap(), vec![3, 0, 0, 0, 0]);
}

#[test]
fn damaged_furnace_bytes_are_refused_and_change_nothing() {
    let bytes = sample_bytes();
    let mut c = Containers::new(items());
    assert!(c.decode_furnaces(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(c.decode_furnaces(&extra).is_err());
    let mut v1 = bytes.clone();
    v1[0] = 1;
    assert!(c.decode_furnaces(&v1).is_err());
    assert!(c.is_empty());
    c.decode_furnaces(&bytes).unwrap();
    assert!(c.decode_furnaces(&bytes).is_err(), "重复坐标");
    assert_eq!(c.len(), 1);
}

#[test]
fn cursor_swaps_follow_the_same_slot_rules() {
    let mut c = world();
    let swap = |slot: u32, from: Option<(ResKey, u32)>, to: Option<(ResKey, u32)>| Intent::Swap {
        pos: POS,
        slot,
        from,
        to,
        expect: None,
    };
    let one = |k: &str| Some((ResKey::plain(k), 1));
    assert!(run(&mut c, &swap(2, None, one("coal"))).is_ok());
    assert_eq!(
        run(&mut c, &swap(2, one("coal"), one("iron_ore"))),
        Err(Reject::Invalid("该物品不是燃料"))
    );
    assert_eq!(
        run(&mut c, &swap(3, None, one("iron"))),
        Err(Reject::Invalid("输出槽不接收放入"))
    );
}
