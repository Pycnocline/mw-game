use mw_economy::*;

#[test]
fn daily_limit_is_atomic() {
    let market = Exchange::from_json(EXCHANGE_JSON).unwrap();
    let mut a = Account::new(12);
    assert_eq!(market.buy(&mut a, "wire", 1, 2, 1), Ok(("wire".into(), 32)));
    assert_eq!(a.coins, 9);
    let mut saved = Account::decode(&a.encode()).unwrap();
    for acc in [&mut a, &mut saved] {
        assert_eq!(market.buy(acc, "wire", 1, 2, 1), Ok(("wire".into(), 32)));
        assert_eq!(acc.coins, 6);
        let old = acc.clone();
        for (times, day) in [(1, 1), (3, 2)] {
            assert_eq!(
                market.buy(acc, "wire", times, 2, day),
                Err(BuyError::LimitReached { limit: 2 })
            );
            assert_eq!(*acc, old);
        }
        assert_eq!(market.buy(acc, "wire", 1, 2, 2), Ok(("wire".into(), 32)));
        assert_eq!(acc.coins, 3);
        assert_eq!(acc.bought("wire", 2), 1);
        assert_eq!(
            market.buy(acc, "wire", 2, 2, 3),
            Err(BuyError::NotEnough { need: 6, have: 3 })
        );
        assert_eq!(acc.bought("wire", 2), 1);
        assert_eq!(market.buy(acc, "wire", 1, 2, 1), Err(BuyError::NotUnlocked));
    }
    assert_eq!(a, saved);
}

#[test]
fn listing_is_stage_specific() {
    use EntryKind::*;
    use Visibility::*;
    let mut m = Exchange::from_json(EXCHANGE_JSON).unwrap();
    assert_eq!(m.entries.len(), 3);
    for (id, kind) in [
        ("older", Material { stage: 0 }),
        ("now", Material { stage: 2 }),
        ("later", Material { stage: 3 }),
        ("light", Convenience { unlock_stage: 3 }),
        ("outside", Material { stage: u8::MAX }),
    ] {
        m.entries.push(ExchangeEntry {
            id: id.into(),
            kind,
            ..m.entries[0].clone()
        });
    }
    let visible = |stage| {
        m.listing(stage)
            .into_iter()
            .map(|(e, v)| (e.id.as_str(), v))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        visible(2),
        [
            ("wire", Buyable),
            ("copper_ingot", Buyable),
            ("torch", NextStage),
            ("now", NextStage),
            ("light", NextStage)
        ]
    );
    assert_eq!(visible(255), [("torch", Buyable), ("light", Buyable)]);
    let mut acc = Account::new(12);
    for id in ["older", "now", "light", "later"] {
        assert_eq!(m.buy(&mut acc, id, 1, 2, 0), Err(BuyError::NotUnlocked));
    }
    assert_eq!(
        m.buy(&mut acc, "torch", 1, 2, 0),
        Err(BuyError::NotUnlocked)
    );
    assert_eq!(acc.coins, 12);
}

#[test]
fn pending_rows_stay_out_of_the_market() {
    let row = r#"{"id":"later","kind":{"material":{"stage":1}},"pending":"待定价"}"#;
    let text = format!(r#"{{"entries":[{row}]}}"#);
    assert!(Exchange::from_json(&text).unwrap().entries.is_empty());
    assert!(Exchange::from_json(&text.replace("待定价", " ")).is_err());
}

#[test]
fn malformed_pricing_cannot_enter_market() {
    for text in [
        EXCHANGE_JSON.replace("torch", "wire"),
        EXCHANGE_JSON.replace("32", "4294967295"),
        EXCHANGE_JSON.replace("3,", "0,"),
        EXCHANGE_JSON.replace("price", "cost"),
    ] {
        assert!(Exchange::from_json(&text).is_err());
    }
}
