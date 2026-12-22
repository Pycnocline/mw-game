//! 村庄状态的测试。

use super::*;
use crate::OFFERS_JSON;

#[test]
fn settle_sell_buy_and_reload() {
    let book = OfferBook::from_json(OFFERS_JSON).unwrap();
    let mut v = VillageState::default();
    assert!(v.is_empty());
    v.settle(7, [1, 2, 3]);
    v.settle(8, [4, 5, 6]);
    assert_eq!(v.member(7).unwrap().resident.profession, Profession::Farmer);
    assert_eq!(v.member(8).unwrap().resident.profession, Profession::Mason);

    // 没工分买不了面包；卖一手小麦得 4，正好够。
    assert_eq!(
        v.quote(&book, 7, "farmer_bread", 0, 0),
        Err(TradeError::Poor { need: 4 })
    );
    let sell = v.quote(&book, 7, "farmer_wheat", 0, 0).unwrap();
    v.commit(7, &sell);
    assert_eq!(v.coins, 4);
    let buy = v.quote(&book, 7, "farmer_bread", 0, 0).unwrap();
    v.commit(7, &buy);
    assert_eq!(v.coins, 0);

    // 石匠不做农人的买卖。
    assert_eq!(
        v.quote(&book, 8, "farmer_wheat", 0, 0),
        Err(TradeError::Unknown)
    );
    assert_eq!(VillageState::decode(&v.encode()), Ok(v.clone()));
    v.leave(7);
    assert!(v.member(7).is_none());
}
