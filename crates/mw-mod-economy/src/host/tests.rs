use super::*;

#[test]
fn tier_follows_affixes_and_distance() {
    // 手算：档位 = clamp(max(词缀,1) + 距离/1024, 上限 4)。
    assert_eq!(elite_bag_tier(0, 0), 1);
    assert_eq!(elite_bag_tier(1, 0), 1);
    assert_eq!(elite_bag_tier(2, 0), 2);
    assert_eq!(elite_bag_tier(1, 1023), 1);
    assert_eq!(elite_bag_tier(1, 1024), 2);
    assert_eq!(elite_bag_tier(2, 2048), 4);
    assert_eq!(elite_bag_tier(2, 5000), 4);
    assert_eq!(elite_bag_tier(u32::MAX, u32::MAX), 4);
}

#[test]
fn horizontal_distance_is_integer_floor() {
    // 3-4-5 直角三角形：(3000, 4000) 毫米换算为 3、4 格，距离 5；y 不参与。
    assert_eq!(horizontal_blocks([3_000, 99_000, 4_000]), 5);
    // 6、7 格：36 + 49 = 85，向下取整为 9。
    assert_eq!(horizontal_blocks([-6_000, 0, 7_000]), 9);
    assert_eq!(horizontal_blocks([0, 0, 0]), 0);
}

#[test]
fn elite_kill_opens_a_bag_of_the_right_tier_once() {
    let mut host = EconomyHost::new(7);
    let got = host.elite_kill(1_000, (42, 1), (1, 0)).unwrap();
    // 一档袋只含一档表里的物品，每组数量为 1（bags.json 一档三组：火把、煤、小袋各 1 件）。
    assert_eq!(got.len(), 1);
    assert!(matches!(got[0].0.as_str(), "torch" | "coal" | "pouch"));
    assert_eq!(got[0].1, 1);
    // 同一只怪重复结算不再发。
    assert!(host.elite_kill(2_000, (42, 1), (1, 0)).unwrap().is_empty());
    // 收件仓已被提空，没有残留。
    assert!(host.inbox(1).is_empty());
}

#[test]
fn higher_tier_bags_pay_more_items() {
    let mut host = EconomyHost::new(7);
    let got = host.elite_kill(1_000, (1, 1), (2, 2048)).unwrap();
    // 4 档表每组数量为 2（炭、背带、皮背包各 2 件）。
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].1, 2);
    assert!(matches!(
        got[0].0.as_str(),
        "charcoal" | "strap" | "leather_pack"
    ));
}

#[test]
fn state_round_trips_and_keeps_the_dedup() {
    let mut host = EconomyHost::new(9);
    host.elite_kill(5_000, (3, 1), (2, 0)).unwrap();
    let bytes = host.save();
    let mut back = EconomyHost::open(9, Some(&bytes)).unwrap();
    assert_eq!(back.save(), bytes);
    assert!(back.elite_kill(6_000, (3, 1), (2, 0)).unwrap().is_empty());
    assert!(EconomyHost::open(9, Some(&bytes[..3])).is_err());
    assert!(EconomyHost::open(9, None).unwrap().save().len() > 4);
}

#[test]
fn clock_never_runs_backwards() {
    let mut host = EconomyHost::new(1);
    host.elite_kill(9_000, (1, 1), (1, 0)).unwrap();
    // 调用方给出更早的时刻时按账本时钟推进，不报错。
    assert!(host.elite_kill(1_000, (2, 1), (1, 0)).is_ok());
}

#[test]
fn oversized_actor_id_is_refused() {
    let mut host = EconomyHost::new(1);
    assert!(host.elite_kill(0, (ELITE_EVENT_BASE, 1), (1, 0)).is_err());
    // 玩家 0 是宿主自己，不能当收奖人。
    assert!(host.elite_kill(0, (1, 0), (1, 0)).is_err());
}
