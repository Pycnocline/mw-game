//! 守恒核对、拒绝映射的单元测试。

use super::*;
use crate::CommandError;

fn k(name: &str) -> ResKey {
    ResKey::plain(name)
}

fn ledger(rows: &[(&str, Place, i64)]) -> Ledger {
    Ledger(rows.iter().map(|(n, p, d)| (k(n), *p, *d)).collect())
}

#[test]
fn balanced_drop_passes_whitelist() {
    let l = ledger(&[
        ("stone", Place::Mint(Reason::BlockDrop), -2),
        ("stone", Place::Inventory(1), 2),
    ]);
    assert_eq!(l.check_conservation(&[Reason::BlockDrop]), Ok(()));
    assert_eq!(l.totals()[&k("stone")], 0);
}

#[test]
fn transfer_between_places_needs_no_reason() {
    let l = ledger(&[
        ("iron", Place::Inventory(1), -3),
        ("iron", Place::Container([0, 1, 2]), 3),
    ]);
    assert_eq!(l.check_conservation(&[]), Ok(()));
}

#[test]
fn unbalanced_ledger_is_invalid() {
    let l = ledger(&[("iron", Place::Inventory(1), 1)]);
    assert_eq!(
        l.check_conservation(&[Reason::Spawn]),
        Err(Reject::Invalid("账本合计不为零"))
    );
}

#[test]
fn reason_outside_whitelist_is_rejected_even_when_balanced() {
    let l = ledger(&[
        ("log", Place::Inventory(1), -1),
        ("log", Place::Burn(Reason::ToolWear), 1),
    ]);
    assert_eq!(
        l.check_conservation(&[Reason::Consume]),
        Err(Reject::Invalid("销毁原因不在白名单内"))
    );
    assert_eq!(l.check_conservation(&[Reason::ToolWear]), Ok(()));
}

#[test]
fn mint_and_burn_directions_are_enforced() {
    let wrong_mint = ledger(&[
        ("a", Place::Mint(Reason::Spawn), 1),
        ("a", Place::Ground(0), -1),
    ]);
    assert_eq!(
        wrong_mint.check_conservation(&[Reason::Spawn]),
        Err(Reject::Invalid("铸造行方向错误"))
    );
    let wrong_burn = ledger(&[
        ("a", Place::Ground(0), 1),
        ("a", Place::Burn(Reason::Consume), -1),
    ]);
    assert_eq!(
        wrong_burn.check_conservation(&[Reason::Consume]),
        Err(Reject::Invalid("销毁行方向错误"))
    );
}

#[test]
fn sums_are_per_key_including_data_and_normalized_order() {
    let a = ResKey::new("tool", vec![("b".into(), vec![2]), ("a".into(), vec![1])]);
    let unsorted = ResKey {
        item: "tool".into(),
        data: vec![("b".into(), vec![2]), ("a".into(), vec![1])],
    };
    let other = ResKey::new("tool", vec![("a".into(), vec![9])]);
    let l = Ledger(vec![
        (unsorted, Place::Inventory(1), -1),
        (a.clone(), Place::Container([0; 3]), 1),
        (other.clone(), Place::Inventory(1), 1),
    ]);
    let totals = l.totals();
    assert_eq!(totals[&a], 0);
    assert_eq!(totals[&other], 1);
    assert!(l.check_conservation(&[]).is_err());
}

#[test]
fn merged_ledgers_cancel_across_domains() {
    let take = ledger(&[("x", Place::Ground(7), -1)]);
    let give = ledger(&[("x", Place::Inventory(1), 1)]);
    assert!(take.check_conservation(&[]).is_err());
    let all = Ledger::merged([take, give]);
    assert_eq!(all.check_conservation(&[]), Ok(()));
}

#[test]
fn reject_maps_to_command_error() {
    let stale = Reject::Stale {
        scope: Scope::whole("base:terrain"),
        expected: 3,
        actual: 5,
    };
    assert_eq!(
        CommandError::from(stale),
        CommandError::Stale {
            expected: 3,
            actual: 5
        }
    );
    assert_eq!(
        CommandError::from(Reject::Conflict),
        CommandError::Rejected("读写集冲突".into())
    );
    assert!(matches!(
        CommandError::from(Reject::NoSpace { key: k("a"), short: 2 }),
        CommandError::Rejected(m) if m.contains("缺 2")
    ));
}
