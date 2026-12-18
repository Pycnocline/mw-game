mod common;

use common::*;
use mw_vault::access::{Acl, Perm};
use mw_vault::media::{Medium, Refusal, Store};
use mw_vault::terminal::{format_ml, Denied, Sort, Tab, Terminal, CANISTER_ML};
use mw_vault::vault::Vault;

fn names(m: Medium, k: u32) -> String {
    match (m, k) {
        (Medium::Item, INGOT) => "Iron ingot".into(),
        (Medium::Item, PLATE) => "Iron plate".into(),
        (Medium::Item, ROD) => "Iron rod".into(),
        (Medium::Fluid, 9) => "Water".into(),
        _ => format!("thing {k}"),
    }
}

fn world() -> Vault {
    let mut v = vault_with(&[(INGOT, 30), (PLATE, 5), (ROD, 12)]);
    v.add_disk(2, Store::disk(Medium::Fluid, 3).unwrap());
    v.insert(Medium::Fluid, 9, 123_456);
    v
}

#[test]
fn search_sort_and_tabs_shape_the_list() {
    let v = world();
    let mut t = Terminal::default();
    let all = t.entries(&v, Perm::ALL, &names, &|_, _| false);
    assert_eq!(all.len(), 4);
    t.search = "IRON".into();
    let hits = t.entries(&v, Perm::ALL, &names, &|_, _| false);
    assert_eq!(
        hits.len(),
        3,
        "case-insensitive, fluids excluded by the name"
    );
    t.sort = Sort::Count;
    t.descending = true;
    assert_eq!(
        t.entries(&v, Perm::ALL, &names, &|_, _| false)[0].name,
        "Iron ingot"
    );
    t.tab = Tab::Fluids;
    t.search.clear();
    let fl = t.entries(&v, Perm::ALL, &names, &|_, _| false);
    assert_eq!((fl.len(), fl[0].count), (1, 123_456));
    t.tab = Tab::Both;
    t.craftable_only = true;
    let craft = t.entries(&v, Perm::ALL, &names, &|m, k| {
        m == Medium::Item && k == PLATE
    });
    assert_eq!(craft.len(), 1);
}

#[test]
fn nobody_without_view_sees_anything_and_the_craft_button_needs_a_processor() {
    let v = world();
    let t = Terminal::default();
    assert!(t.entries(&v, Perm::NONE, &names, &|_, _| false).is_empty());
    assert!(!t.craft_button(Perm::ALL, false));
    assert!(!t.craft_button(Perm::VIEW, true));
    assert!(t.craft_button(Perm::ALL, true));
}

#[test]
fn put_and_take_check_rights_and_report_why() {
    let mut v = vault_with(&[(INGOT, 10)]);
    let t = Terminal::default();
    assert_eq!(
        t.put(&mut v, Perm::VIEW, ITEM, INGOT, 5),
        Err(Denied::Permission)
    );
    assert_eq!(t.put(&mut v, Perm::INSERT, ITEM, INGOT, 5), Ok(5));
    assert_eq!(
        t.take(&mut v, Perm::VIEW, ITEM, INGOT, 5, 64),
        Err(Denied::Permission)
    );
    assert_eq!(
        t.take(&mut v, Perm::EXTRACT, ITEM, INGOT, 100, 64),
        Ok(15),
        "only 15 exist"
    );
    assert_eq!(
        t.take(&mut v, Perm::EXTRACT, ITEM, INGOT, 1, 64),
        Err(Denied::Short { have: 0 })
    );
    let mut full = Vault::new();
    full.add_disk(1, Store::disk(ITEM, 1).unwrap().with_whitelist([7]));
    assert_eq!(
        t.put(&mut full, Perm::INSERT, ITEM, 8, 1),
        Err(Denied::Refused(Refusal::NotAllowed))
    );
}

#[test]
fn fluids_show_in_millilitres_and_the_canister_holds_2400() {
    assert_eq!(format_ml(123_456), "123,456 毫升");
    assert_eq!(format_ml(999), "999 毫升");
    assert_eq!(format_ml(1_000), "1,000 毫升");
    let mut v = world();
    let t = Terminal::default();
    assert_eq!(
        t.take(
            &mut v,
            Perm::EXTRACT,
            Medium::Fluid,
            9,
            u64::MAX,
            CANISTER_ML
        ),
        Ok(2_400)
    );
    assert_eq!(format_ml(v.total(Medium::Fluid, 9)), "121,056 毫升");
}

#[test]
fn permissions_belong_to_the_network_and_pocket_terminals_use_the_intersection() {
    let mut acl = Acl::new(1);
    assert!(acl.set(1, 2, Perm::VIEW.or(Perm::EXTRACT)));
    assert!(!acl.set(2, 3, Perm::ALL), "only managers may edit");
    assert!(
        !acl.set(1, 1, Perm::VIEW),
        "the last manager keeps the right"
    );
    assert!(acl.perm(9) == Perm::NONE);
    // Owner bound the terminal, the reader holds it: the reader's rights decide.
    let shared = acl.shared(1, 2);
    assert!(shared.has(Perm::EXTRACT) && !shared.has(Perm::INSERT));
    assert_eq!(
        acl.shared(2, 9),
        Perm::NONE,
        "a holder without rights gets nothing"
    );
    assert!(acl.set(1, 2, Perm::NONE));
    assert_eq!(acl.perm(2), Perm::NONE);
}
