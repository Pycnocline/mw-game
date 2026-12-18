use mw_vault::federation::{Federation, GateError, GateOpts};
use mw_vault::media::{Medium, Store};
use mw_vault::vault::Vault;

const ITEM: Medium = Medium::Item;

fn net(count: u64) -> Vault {
    let mut v = Vault::new();
    let mut d = Store::disk(ITEM, 2).unwrap();
    d.insert(1, count);
    v.add_disk(1, d);
    v
}

#[test]
fn downstream_sees_upstream_and_loops_are_refused() {
    let mut f = Federation::new();
    for (id, n) in [(1, 10), (2, 20), (3, 30)] {
        f.add_net(id, net(n));
    }
    // Net 2 reads net 1, net 3 reads net 2.
    f.connect(2, 1, GateOpts::default()).unwrap();
    f.connect(3, 2, GateOpts::default()).unwrap();
    assert_eq!(f.visible(3, ITEM, 1), 60);
    assert_eq!(f.visible(1, ITEM, 1), 10);
    // Net 1 reading net 3 would close the loop.
    assert_eq!(f.connect(1, 3, GateOpts::default()), Err(GateError::Cycle));
    assert_eq!(f.connect(1, 1, GateOpts::default()), Err(GateError::Cycle));
    assert_eq!(
        (
            f.visible(1, ITEM, 1),
            f.visible(2, ITEM, 1),
            f.visible(3, ITEM, 1)
        ),
        (10, 30, 60)
    );
}

#[test]
fn the_same_upstream_is_counted_once_over_two_paths() {
    let mut f = Federation::new();
    for (id, n) in [(1, 10), (2, 0), (3, 0), (4, 0)] {
        f.add_net(id, net(n));
    }
    f.connect(2, 1, GateOpts::default()).unwrap();
    f.connect(3, 1, GateOpts::default()).unwrap();
    f.connect(4, 2, GateOpts::default()).unwrap();
    f.connect(4, 3, GateOpts::default()).unwrap();
    assert_eq!(f.visible(4, ITEM, 1), 10);
    assert_eq!(f.extract(4, ITEM, 1, 25), 10);
}

#[test]
fn whitelist_and_one_way_limit_what_passes() {
    let mut f = Federation::new();
    f.add_net(1, net(10));
    f.add_net(2, net(0));
    let opts = GateOpts {
        whitelist: Some([1].into()),
        one_way: true,
    };
    f.connect(2, 1, opts).unwrap();
    assert_eq!(f.visible(2, ITEM, 1), 10);
    assert_eq!(f.visible(2, ITEM, 2), 0);
    // One way: net 2's own disk takes what it can, the rest stays with the source.
    f.net_mut(2)
        .unwrap()
        .store_mut(1)
        .unwrap()
        .insert(5, 48_000);
    let dep = f.insert(2, ITEM, 1, 500);
    assert_eq!((dep.stored, dep.rest), (0, 500));
    assert_eq!(
        f.net(1).unwrap().total(ITEM, 1),
        10,
        "nothing is written upstream"
    );
}

#[test]
fn disconnecting_hides_the_upstream_again() {
    let mut f = Federation::new();
    f.add_net(1, net(10));
    f.add_net(2, net(1));
    f.connect(2, 1, GateOpts::default()).unwrap();
    assert_eq!(f.visible(2, ITEM, 1), 11);
    f.disconnect(2, 1);
    assert_eq!(f.visible(2, ITEM, 1), 1);
    assert_eq!(
        f.connect(9, 1, GateOpts::default()),
        Err(GateError::Unknown)
    );
}
