//! 交易账的测试。期望值按规则手算。

use super::*;
use crate::{Profession, OFFERS_JSON};

fn book() -> OfferBook {
    OfferBook::from_json(
        r#"{"offers":[
        {"id":"wheat","profession":"farmer","side":"sell","item":"produce_wheat","count":16,"price":4,"daily_limit":5,"gate":{"from":0}},
        {"id":"bread","profession":"farmer","side":"buy","item":"bread","count":2,"price":3,"daily_limit":2,"gate":{"from":0}},
        {"id":"ingot","profession":"smith","side":"buy","item":"copper_ingot","count":4,"price":6,"daily_limit":3,"gate":{"material":1}}
    ]}"#,
    )
    .unwrap()
}

#[test]
fn selling_more_in_one_day_pays_less_down_to_half() {
    let (book, mut ledger) = (book(), Ledger::default());
    // 原价 4、限 5 手：五手依次是 4、4、3、3、2。
    let all = ledger.quote(&book, "wheat", 5, 0, 7).unwrap();
    assert_eq!((all.coins, all.items), (16, 80));
    let first = ledger.quote(&book, "wheat", 2, 0, 7).unwrap();
    assert_eq!(first.coins, 8);
    ledger.commit(&first);
    assert_eq!(ledger.quote(&book, "wheat", 3, 0, 7).unwrap().coins, 8);
}

#[test]
fn daily_limit_restocks_on_the_next_day() {
    let (book, mut ledger) = (book(), Ledger::default());
    let both = ledger.quote(&book, "bread", 2, 0, 1).unwrap();
    assert_eq!((both.coins, both.items), (6, 4));
    ledger.commit(&both);
    assert_eq!(
        ledger.quote(&book, "bread", 1, 0, 1),
        Err(TradeError::SoldOut { left: 0 })
    );
    assert_eq!(ledger.quote(&book, "bread", 1, 0, 2).unwrap().coins, 3);
}

#[test]
fn a_material_opens_only_after_its_era() {
    let (book, ledger) = (book(), Ledger::default());
    assert_eq!(
        ledger.quote(&book, "ingot", 1, 1, 0),
        Err(TradeError::Locked)
    );
    assert!(ledger.quote(&book, "ingot", 1, 2, 0).is_ok());
    assert_eq!(book.open_for(Profession::Smith, 1).count(), 0);
    assert_eq!(
        ledger.quote(&book, "ingot", 0, 2, 0),
        Err(TradeError::Unknown)
    );
}

#[test]
fn builtin_offers_give_every_profession_both_sides_from_the_start() {
    let book = OfferBook::from_json(OFFERS_JSON).unwrap();
    for profession in Profession::ALL {
        for side in [Side::Sell, Side::Buy] {
            let open = book.open_for(profession, 0).any(|o| o.side == side);
            assert!(open, "{profession:?} {side:?}");
        }
    }
}

#[test]
fn buying_back_what_was_sold_never_makes_coins() {
    let book = OfferBook::from_json(OFFERS_JSON).unwrap();
    for buy in book.all().iter().filter(|o| o.side == Side::Buy) {
        for sell in book.all().iter().filter(|o| o.side == Side::Sell) {
            if buy.item == sell.item {
                // 单件收购价必须低于单件售价。
                assert!(
                    sell.price * buy.count < buy.price * sell.count,
                    "{}",
                    buy.item
                );
            }
        }
    }
}
