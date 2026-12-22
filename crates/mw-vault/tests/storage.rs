use mw_vault::media::{Medium, Refusal, Store};
use mw_vault::vault::{PortAccess, Vault};

const ITEM: Medium = Medium::Item;

fn disk(tier: u8) -> Store {
    Store::disk(ITEM, tier).unwrap()
}

#[test]
fn tier_limits_follow_the_design_table() {
    use mw_vault::media::disk_limits;
    let kinds: Vec<_> = (1..=7)
        .map(|t| disk_limits(ITEM, t).unwrap().kinds)
        .collect();
    let totals: Vec<_> = (1..=7)
        .map(|t| disk_limits(ITEM, t).unwrap().total)
        .collect();
    assert_eq!(kinds, [12, 24, 48, 96, 192, 384, 768]);
    let expected = [
        6_000,
        48_000,
        384_000,
        3_072_000,
        24_576_000,
        196_608_000,
        1_572_864_000,
    ];
    assert_eq!(totals, expected);
    let fluid: Vec<_> = (1..=7)
        .map(|t| disk_limits(Medium::Fluid, t).unwrap().total)
        .collect();
    let expected = [
        64_000,
        512_000,
        4_096_000,
        32_768_000,
        262_144_000,
        2_097_152_000,
        16_777_216_000,
    ];
    assert_eq!(fluid, expected);
    assert!(disk_limits(ITEM, 0).is_none() && disk_limits(ITEM, 8).is_none());
}

#[test]
fn kinds_and_total_are_separate_limits() {
    // 11 kinds, 5,990 items on a tier-1 disk.
    let mut d = disk(1);
    for k in 0..10 {
        d.insert(k, 1);
    }
    d.insert(10, 5_980);
    assert_eq!((d.kinds(), d.used()), (11, 5_990));
    let x = d.insert(100, 20);
    assert_eq!((x.taken, x.reason), (10, Some(Refusal::TotalFull)));
    // Y: the disk is now at 12 kinds and full.
    let y = d.insert(101, 5);
    assert_eq!((y.taken, y.reason), (0, Some(Refusal::KindsFull)));
    assert_eq!(d.extract(100, 5), 5);
    assert_eq!((d.kinds(), d.used()), (12, 5_995));
    let y = d.insert(101, 5);
    assert_eq!((y.taken, y.reason), (0, Some(Refusal::KindsFull)));
}

#[test]
fn fluid_disk_has_two_limits_too() {
    let mut d = Store::disk(Medium::Fluid, 1).unwrap();
    d.insert(1, 60_000);
    d.insert(2, 2_000);
    let c = d.insert(3, 5_000);
    assert_eq!((c.taken, c.reason), (2_000, Some(Refusal::TotalFull)));
    let e = d.insert(4, 100);
    assert_eq!((e.taken, e.reason), (0, Some(Refusal::TotalFull)));
}

#[test]
fn priority_decides_where_things_go_and_the_reverse_where_they_come_from() {
    let iron = 7;
    let mut v = Vault::new();
    v.add_disk(1, disk(1).with_priority(5).with_whitelist([iron]));
    let mut q = disk(1);
    q.insert(iron, 30);
    v.add_disk(2, q);
    let dep = v.insert(ITEM, iron, 50);
    assert_eq!((dep.stored, dep.rest), (50, 0));
    assert_eq!(v.store(1).unwrap().count(iron), 50);
    assert_eq!(v.extract(ITEM, iron, 40), 40);
    assert_eq!(v.store(2).unwrap().count(iron), 0);
    assert_eq!(v.store(1).unwrap().count(iron), 40);
}

#[test]
fn same_priority_prefers_disks_that_already_hold_it_then_lower_id() {
    let mut v = Vault::new();
    v.add_disk(1, disk(1));
    let mut two = disk(1);
    two.insert(9, 1);
    v.add_disk(2, two);
    v.add_disk(3, disk(1));
    v.insert(ITEM, 9, 10);
    assert_eq!(v.store(2).unwrap().count(9), 11);
    v.insert(ITEM, 5, 10);
    assert_eq!(v.store(1).unwrap().count(5), 10);
}

#[test]
fn what_does_not_fit_stays_with_the_source_with_a_reason() {
    let mut v = Vault::new();
    v.add_disk(1, disk(1));
    let dep = v.insert(ITEM, 1, 6_500);
    assert_eq!(
        (dep.stored, dep.rest, dep.reason),
        (6_000, 500, Some(Refusal::TotalFull))
    );
    let mut w = Vault::new();
    w.add_disk(1, disk(1).with_whitelist([2]));
    let dep = w.insert(ITEM, 1, 5);
    assert_eq!((dep.rest, dep.reason), (5, Some(Refusal::NotAllowed)));
}

#[test]
fn disks_keep_contents_when_moved_between_racks() {
    let mut v = Vault::new();
    v.add_disk(1, disk(2));
    v.insert(ITEM, 3, 100);
    let taken = v.remove_disk(1).unwrap();
    assert_eq!(v.total(ITEM, 3), 0);
    let mut other = Vault::new();
    other.add_disk(77, taken);
    assert_eq!(other.total(ITEM, 3), 100);
}

fn chest() -> Store {
    let mut s = Store::new(
        ITEM,
        mw_vault::media::Limits {
            kinds: 27,
            total: 1_728,
        },
    );
    s.insert(1, 12);
    s
}

#[test]
fn external_container_appears_and_disappears_with_its_ports() {
    let rw = PortAccess { read_only: false };
    let mut v = Vault::new();
    let mut d = disk(1);
    d.insert(1, 8);
    v.add_disk(1, d);
    v.attach(500, 1, rw, chest);
    assert_eq!(v.total(ITEM, 1), 20);
    v.detach(500, 1);
    assert_eq!(v.total(ITEM, 1), 8);
    v.attach(500, 2, rw, chest);
    assert_eq!(v.total(ITEM, 1), 20);
}

#[test]
fn one_container_through_two_ports_counts_once_and_needs_a_writable_path() {
    let (rw, ro) = (
        PortAccess { read_only: false },
        PortAccess { read_only: true },
    );
    let mut v = Vault::new();
    let mut d = disk(1);
    d.insert(1, 8);
    v.add_disk(1, d);
    v.attach(500, 1, rw, chest);
    v.attach(500, 2, ro, chest);
    assert_eq!(v.total(ITEM, 1), 20);
    v.detach(500, 1);
    assert_eq!(
        v.total(ITEM, 1),
        20,
        "still visible through the read-only port"
    );
    assert_eq!(v.extract(ITEM, 1, 20), 8, "only the disk can be taken from");
    v.detach(500, 2);
    assert_eq!(
        v.total(ITEM, 1),
        0,
        "the disk was emptied and the container is gone"
    );
}

#[test]
fn listing_sums_every_visible_source() {
    let mut v = Vault::new();
    let mut a = disk(1);
    a.insert(1, 5);
    let mut b = disk(1);
    b.insert(1, 6);
    b.insert(2, 1);
    v.add_disk(1, a);
    v.add_disk(2, b);
    let list = v.listing(ITEM);
    assert_eq!((list[&1], list[&2]), (11, 1));
    assert!(v.listing(Medium::Fluid).is_empty());
}
