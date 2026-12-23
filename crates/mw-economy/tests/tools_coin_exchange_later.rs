//! 兑换机后期玩法验收：读分片，驱动 `tools_coin_exchange_later` 与既有兑换表、任务账本。
//! 期望值由 Issue 说明列（钱包切换、每日限购随队友缩放、阶段可见性等）手工推导。

use mw_economy::tools_coin_exchange_later::*;
use mw_economy::*;
use serde_json::Value;
use std::collections::BTreeSet;

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn ids(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().or(e["id"].as_str()).unwrap().to_owned())
        .collect()
}

fn market() -> Exchange {
    Exchange::from_json(EXCHANGE_JSON).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let want = ids(&read("shard-plan.json")["tools-coin-exchange-later"]);
    let shard = read("shards/tools-coin-exchange-later/shard.json");
    assert_eq!(want.len(), 10);
    assert_eq!(want, ids(&shard["entries"]));
    let e = |id: &str| {
        shard["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        e("base:exchange_machine")["fields"]["power_draw"],
        MACHINE_POWER_DRAW
    );
    assert_eq!(e("base:exchange_machine")["tier"], MACHINE_TIER);
    assert_eq!(
        e("base:ui_exchange_cooldown")["fields"]["provisional"],
        true
    );
    for t in STOCK_TIERS {
        let id = stock_id(t).unwrap();
        assert_eq!(e(id)["fields"]["stage"], t);
    }
    assert_eq!(stock_id(0), None);
    assert_eq!(stock_id(5), None);
}

#[test]
fn wallet_switch_and_destinations() {
    let mut w = Wallets::new(10, 4);
    assert_eq!(w.toggle(), WalletKind::Team);
    assert_eq!(w.toggle(), WalletKind::Personal);
    assert_eq!(w.deposit(WalletKind::Personal, WalletKind::Team, 6), Ok(()));
    assert_eq!((w.personal, w.team), (4, 10));
    assert_eq!(
        w.deposit(WalletKind::Personal, WalletKind::Team, 5),
        Err(WalletError::NotEnough { need: 5, have: 4 })
    );
    assert_eq!((w.personal, w.team), (4, 10));
    assert_eq!(w.refund(WalletKind::Personal, 3), Ok(()));
    assert_eq!(w.refund(WalletKind::Team, 2), Ok(()));
    assert_eq!((w.personal, w.team), (7, 12));
    let mut full = Wallets::new(1, u64::MAX);
    assert_eq!(
        full.deposit(WalletKind::Personal, WalletKind::Team, 1),
        Err(WalletError::Overflow)
    );
    assert_eq!((full.personal, full.team), (1, u64::MAX));
}

#[test]
fn buying_charges_the_selected_wallet_atomically() {
    let ex = market();
    let mut w = Wallets::new(0, 9);
    let mut acc = Account::new(0);
    // 个人钱包没钱：失败且什么都不变。
    assert_eq!(
        w.buy(&ex, &mut acc, "wire", 1, 2, 1),
        Err(BuyError::NotEnough { need: 3, have: 0 })
    );
    assert_eq!((w.personal, w.team, acc.bought("wire", 1)), (0, 9, 0));
    w.toggle();
    assert_eq!(
        w.buy(&ex, &mut acc, "wire", 2, 2, 1),
        Ok(("wire".into(), 64))
    );
    assert_eq!((w.personal, w.team, acc.bought("wire", 1)), (0, 3, 2));
}

#[test]
fn limit_scales_with_online_teammates_and_resets_by_game_time() {
    let ex = market();
    let wire = &ex.entries[0];
    assert_eq!(scaled_limit(2, 0), 2);
    assert_eq!(scaled_limit(2, 3), 6);
    assert_eq!(scaled_limit(u32::MAX, 2), u32::MAX);
    let mut acc = Account::new(100);
    let scaled = scaled_exchange(&ex, 3);
    assert_eq!(
        scaled.buy(&mut acc, "wire", 5, 2, 1),
        Ok(("wire".into(), 160))
    );
    let v = limit_view(wire, &acc, 3, 1);
    assert_eq!((v.limit, v.used, v.remaining), (6, 5, 1));
    assert_eq!(
        scaled.buy(&mut acc, "wire", 2, 2, 1),
        Err(BuyError::LimitReached { limit: 6 })
    );
    // 队友下线后上限回到 2，剩余次数饱和为 0。
    assert_eq!(limit_view(wire, &acc, 1, 1).remaining, 0);
    // 次日用满。
    assert_eq!(limit_view(wire, &acc, 3, 2).remaining, 6);
    let day = 1_200_000;
    assert_eq!(reset_in_ms(0, day), day);
    assert_eq!(reset_in_ms(day - 1, day), 1);
    assert_eq!(reset_in_ms(day, day), day);
    assert_eq!(reset_in_ms(5, 0), 0);
}

#[test]
fn balance_view_counts_only_buyable_entries() {
    let ex = market();
    let mut acc = Account::new(50);
    ex.buy(&mut acc, "wire", 1, 2, 1).unwrap();
    let v = balance_view(&ex, &acc, acc.coins, 2, 1, 1);
    // 阶段 2 可买铜线和铜锭两条，各限 2 次。
    assert_eq!((v.coins, v.used_today, v.quota_today), (47, 1, 4));
    // 玩家阶段 1 时材料条目 stage 1 只是下一阶段，不计入额度。
    let v = balance_view(&ex, &acc, acc.coins, 1, 1, 1);
    assert_eq!((v.used_today, v.quota_today), (0, 0));
    assert_eq!(stock_tier(EntryKind::Material { stage: 3 }), 3);
    assert_eq!(stock_tier(EntryKind::Convenience { unlock_stage: 2 }), 2);
    let listing = ex.listing(1);
    assert_eq!(listing[0].1, Visibility::NextStage);
}

fn rows() -> Vec<Row> {
    [
        ("a", "wire", 3),
        ("b", "torch", 8),
        ("c", "Wire cutter", 5),
        ("d", "plank", 3),
    ]
    .iter()
    .map(|(id, name, price)| Row {
        id: (*id).into(),
        name: (*name).into(),
        price: *price,
    })
    .collect()
}

#[test]
fn search_sort_favorites_and_layout() {
    let rows = rows();
    let mut prefs = Prefs::default();
    let names = |hits: Vec<&Row>| hits.iter().map(|r| r.id.as_str()).collect::<String>();
    assert_eq!(names(search(&rows, "WIRE", SortBy::Name, &prefs)), "ca");
    assert_eq!(names(search(&rows, "", SortBy::PriceAsc, &prefs)), "adcb");
    assert_eq!(names(search(&rows, "", SortBy::PriceDesc, &prefs)), "bcad");
    assert!(prefs.toggle_favorite("d"));
    assert_eq!(names(search(&rows, "", SortBy::PriceDesc, &prefs)), "dbca");
    assert!(!prefs.toggle_favorite("d"));
    assert_eq!(prefs.layout, Layout::List);
    assert_eq!(prefs.toggle_layout(), Layout::Tiles);
    assert_eq!(prefs.toggle_layout(), Layout::List);
}

#[test]
fn quest_gate_shows_what_is_missing() {
    let quests = vec![
        Quest {
            id: "q1".into(),
            chapter: "g1".into(),
            goal: Goal::Obtain("log".into()),
            star: false,
            reward: Reward::Coins(1),
            optional: false,
        },
        Quest {
            id: "q2".into(),
            chapter: "g1".into(),
            goal: Goal::Place("bench".into()),
            star: false,
            reward: Reward::Coins(1),
            optional: false,
        },
    ];
    let need = vec!["q1".to_owned(), "q2".to_owned()];
    let mut book = Book::default();
    assert_eq!(missing_quests(&need, &book), ["q1", "q2"]);
    book.apply(&quests, 1, 7, &Event::Obtained("log".into()));
    assert_eq!(missing_quests(&need, &book), ["q2"]);
    assert!(!gate_open(&need, &book));
    book.apply(&quests, 2, 8, &Event::Placed("bench".into()));
    assert!(gate_open(&need, &book));
    assert!(gate_open(&[], &Book::default()));
}

#[test]
fn machine_delivers_to_storage_when_networked() {
    assert_eq!(destination(true), Destination::NetworkStorage);
    assert_eq!(destination(false), Destination::Player);
}
