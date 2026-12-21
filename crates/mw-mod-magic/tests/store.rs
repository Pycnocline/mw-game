//! 谐质存储终端站点的契约。期望值手算（元件容量 1,000/8,000/64,000，1 级最多 4 种）。

use mw_mod_magic::{EssenceStore, EssenceStoreModule, StoreView, MAX_CELLS, STORE_ID};
use mw_runtime::sites::{Site, SiteViews};
use mw_runtime::{BlockPos, ModuleSet, RawCmd, WorldConfig};

fn n(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

#[test]
fn insert_respects_capacity_and_kind_limit() {
    let mut s = EssenceStore::place(&[]).unwrap();
    // 1 级元件容量 1000：600 全收，再来 600 只收 400。
    assert_eq!(n(s.edit("insert", &["rigid", "600"]).unwrap()), 600);
    assert_eq!(n(s.edit("insert", &["rigid", "600"]).unwrap()), 400);
    assert_eq!(s.view().stock.values().sum::<u32>(), 1000);
    // 满了之后别的种类一点也放不进。
    assert_eq!(n(s.edit("insert", &["flow", "5"]).unwrap()), 0);
    // 1 级最多 4 种：新元件另算，先看单元件的种类上限。
    let mut t = EssenceStore::place(&["1"]).unwrap();
    for k in ["rigid", "flow", "heat", "ash", "decay"] {
        let got = n(t.edit("insert", &[k, "10"]).unwrap());
        assert_eq!(got, if k == "decay" { 0 } else { 10 }, "{k}");
    }
}

#[test]
fn order_reserves_and_withdraw_leaves_reserved() {
    let mut s = EssenceStore::place(&["2"]).unwrap();
    s.edit("insert", &["rigid", "600"]).unwrap();
    s.edit("order", &["1", "rigid", "500"]).unwrap();
    // 存量 600、预留 500，自由量 100，取 600 只给 100。
    assert_eq!(n(s.edit("withdraw", &["rigid", "600"]).unwrap()), 100);
    let v = s.view();
    assert_eq!(v.stock.values().sum::<u32>(), 500);
    assert_eq!(v.reserved.values().sum::<u32>(), 500);
    // 再下单缺 200；批次号重复也失败。
    assert_eq!(
        s.edit("order", &["2", "rigid", "200"]).unwrap_err(),
        "缺口：rigid=200"
    );
    assert_eq!(
        s.edit("order", &["1", "rigid", "0"]).unwrap_err(),
        "数量为零或谐质重复"
    );
    s.edit("insert", &["rigid", "50"]).unwrap();
    assert_eq!(
        s.edit("order", &["1", "rigid", "10"]).unwrap_err(),
        "批次号已存在"
    );
}

#[test]
fn cells_grow_up_to_the_cap_and_capacity_adds_up() {
    let mut s = EssenceStore::place(&[]).unwrap();
    s.edit("cell", &["3"]).unwrap();
    // 1,000 加 64,000。
    assert_eq!(s.view().capacity, 65_000);
    for _ in 2..MAX_CELLS {
        s.edit("cell", &["1"]).unwrap();
    }
    assert!(s.edit("cell", &["1"]).is_err());
    assert_eq!(s.view().cells, MAX_CELLS);
    assert!(s.edit("cell", &["4"]).is_err());
    assert!(EssenceStore::place(&["1", "2"]).is_err());
}

#[test]
fn save_round_trip_keeps_stock_and_reservations() {
    let mut s = EssenceStore::place(&["2"]).unwrap();
    s.edit("cell", &["3"]).unwrap();
    s.edit("insert", &["rigid", "700"]).unwrap();
    s.edit("insert", &["free", "30"]).unwrap();
    s.edit("order", &["7", "rigid", "300"]).unwrap();
    let back = EssenceStore::decode(&s.encode()).unwrap();
    assert_eq!(back, s);
    assert_eq!(back.view(), s.view());
    let bytes = s.encode();
    assert!(EssenceStore::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(EssenceStore::decode(&extra).is_err());
}

#[test]
fn dismantle_receipt_lists_stock() {
    let mut s = EssenceStore::place(&[]).unwrap();
    s.edit("insert", &["rigid", "500"]).unwrap();
    s.edit("insert", &["free", "20"]).unwrap();
    assert_eq!(
        String::from_utf8(s.dismantle(None).unwrap()).unwrap(),
        "stock:rigid=500,free=20"
    );
}

#[test]
fn runs_through_the_runtime_host() {
    let mut set = ModuleSet::new();
    set.add(EssenceStoreModule);
    let mut w = set.build(WorldConfig::default()).expect("装配");
    let mut op = 0;
    let mut send = |text: &str| {
        op += 1;
        let rev = w.revision(STORE_ID).unwrap();
        w.submit(RawCmd {
            player: 1,
            op,
            expected_revision: rev,
            target: STORE_ID.into(),
            payload: text.as_bytes().to_vec(),
        })
        .map(|r| r.output)
        .map_err(|e| format!("{e:?}"))
    };
    send("place 4 0 0").unwrap();
    assert_eq!(n(send("insert 4 0 0 rigid 250").unwrap()), 250);
    let (_, snap) = w.snapshot::<SiteViews<StoreView>>().unwrap();
    let v = snap.get(&BlockPos::new(4, 0, 0)).unwrap();
    assert_eq!(v.stock.values().sum::<u32>(), 250);
}
