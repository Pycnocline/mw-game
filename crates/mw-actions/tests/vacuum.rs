//! 吸物箱吸取动作：整堆吸入、放得下多少吸多少、账平衡、范围与名单卡、整条拒绝。
mod basekit;

use basekit::*;
use mw_actions::vacuum::{commit_vacuum, run_vacuum, VacuumRequest, RECEIPT};
use mw_runtime::action::{Place, Reject, ResKey};

const CHEST: [i32; 3] = [10, 65, 10];

fn req(drop_id: u64) -> VacuumRequest {
    VacuumRequest {
        chest: CHEST,
        drop_id,
        pulse: 4,
        now_ms: 2000,
        range: 6,
        allow: None,
        expect: Vec::new(),
    }
}

fn in_chest(w: &World, item: &str) -> i64 {
    w.chests
        .get(CHEST)
        .unwrap()
        .keyed()
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.item == item)
        .map(|(_, n)| i64::from(n))
        .sum()
}

fn step(w: &mut World, r: &VacuumRequest) -> Result<(), Reject> {
    let out = run_vacuum(&w.views(), r)?;
    commit_vacuum(out.stages, &mut w.drops, &mut w.chests, r.now_ms);
    Ok(())
}

#[test]
fn whole_pile_moves_into_chest_with_balanced_ledger() {
    let mut w = World::new();
    w.put_chest(CHEST, &[("stone", 3)]);
    let id = w.put_drop([12.5, 65.5, 8.5], "stone", 10);
    let out = run_vacuum(&w.views(), &req(id)).unwrap();
    // 地面减 10、箱子加 10，没有铸造与销毁。
    let key = ResKey::plain("stone");
    let mut rows = out.ledger.0.clone();
    rows.sort();
    assert_eq!(rows.len(), 2);
    assert!(rows.contains(&(key.clone(), Place::Ground(id), -10)));
    assert!(rows.contains(&(key, Place::Container(CHEST), 10)));
    let mut want = vec![RECEIPT, 10, 0, 0, 0];
    want.extend(id.to_le_bytes());
    assert_eq!(out.output, want);
    commit_vacuum(out.stages, &mut w.drops, &mut w.chests, 2000);
    assert_eq!(in_chest(&w, "stone"), 13);
    assert_eq!(w.total("stone"), 13);
    assert!(mw_mod_drops::DropsRead::get(&w.drops, id).is_none());
}

#[test]
fn takes_only_what_fits_and_leaves_the_rest_on_the_ground() {
    let mut w = World::new();
    // 26 格泥土填满，另 1 格石头 60 件：石头只剩 4 件空位。
    let mut stacks = vec![("stone", 60)];
    stacks.extend(std::iter::repeat_n(("dirt", 64), 26));
    w.put_chest(CHEST, &stacks);
    let id = w.put_drop([10.5, 65.5, 10.5], "stone", 10);
    step(&mut w, &req(id)).unwrap();
    assert_eq!(in_chest(&w, "stone"), 64);
    assert_eq!(mw_mod_drops::DropsRead::get(&w.drops, id).unwrap().count, 6);
    assert_eq!(w.total("stone"), 70);
}

#[test]
fn full_chest_refuses_and_changes_nothing() {
    let mut w = World::new();
    w.put_chest(CHEST, &vec![("dirt", 64); 27]);
    let id = w.put_drop([10.5, 65.5, 10.5], "stone", 5);
    let before = w.digest();
    assert!(matches!(
        step(&mut w, &req(id)),
        Err(Reject::NoSpace { short: 5, .. })
    ));
    assert_eq!(w.digest(), before);
    assert_eq!(w.total("stone"), 5);
}

#[test]
fn range_is_per_axis_in_cells() {
    let mut w = World::new();
    w.put_chest(CHEST, &[]);
    // 掉落所在格 x=16，与箱子差 6，仍在范围内；x=17 差 7，出界。
    let near = w.put_drop([16.9, 65.5, 10.5], "stone", 1);
    let far = w.put_drop([17.1, 65.5, 10.5], "stone", 1);
    assert!(run_vacuum(&w.views(), &req(near)).is_ok());
    assert_eq!(
        run_vacuum(&w.views(), &req(far)).unwrap_err(),
        Reject::OutOfReach
    );
    // 负方向：x=4 差 6 在内，x=3.9 所在格 3 差 7 出界。
    let neg_in = w.put_drop([4.2, 65.5, 10.5], "dirt", 1);
    let neg_out = w.put_drop([3.9, 65.5, 10.5], "dirt", 1);
    assert!(run_vacuum(&w.views(), &req(neg_in)).is_ok());
    assert_eq!(
        run_vacuum(&w.views(), &req(neg_out)).unwrap_err(),
        Reject::OutOfReach
    );
}

#[test]
fn allow_list_filters_by_item() {
    let mut w = World::new();
    w.put_chest(CHEST, &[]);
    let stone = w.put_drop([10.5, 65.5, 10.5], "stone", 2);
    let dirt = w.put_drop([10.5, 65.5, 11.5], "dirt", 2);
    let mut r = req(stone);
    r.allow = Some(vec!["stone".into()]);
    assert!(run_vacuum(&w.views(), &r).is_ok());
    r.drop_id = dirt;
    assert!(matches!(
        run_vacuum(&w.views(), &r),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn missing_chest_or_drop_is_refused() {
    let mut w = World::new();
    let id = w.put_drop([10.5, 65.5, 10.5], "stone", 1);
    assert_eq!(
        run_vacuum(&w.views(), &req(id)).unwrap_err(),
        Reject::Missing
    );
    w.put_chest(CHEST, &[]);
    assert_eq!(
        run_vacuum(&w.views(), &req(id + 99)).unwrap_err(),
        Reject::Missing
    );
}

#[test]
fn stale_expectation_is_refused() {
    let mut w = World::new();
    w.put_chest(CHEST, &[]);
    let id = w.put_drop([10.5, 65.5, 10.5], "stone", 1);
    let mut r = req(id);
    r.expect = vec![mw_runtime::action::Pin {
        scope: mw_runtime::action::Scope {
            domain: mw_mod_drops::DROPS_ID,
            key: mw_runtime::action::ScopeKey::Whole,
        },
        rev: 999,
    }];
    assert!(matches!(
        run_vacuum(&w.views(), &r),
        Err(Reject::Stale { .. })
    ));
}
