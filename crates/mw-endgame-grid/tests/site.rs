//! 登记：放下、拆掉后客户端静默、存档往返、一格一台。
use mw_endgame::catalyst::Forge;
use mw_endgame::resolver::{Resolver, Rings, SampleKind, Yield};
use mw_endgame_grid::site::kind;
use mw_endgame_grid::{CatalystUnit, CollectorUnit, ResolverUnit, Site, TowerSite};
use mw_power::*;

fn port() -> Port {
    Port {
        node: 0,
        tier: 7,
        width: 1,
        seq: 0,
    }
}

fn resolver() -> ResolverUnit {
    let k = SampleKind {
        item: 1,
        level: 1,
        yields: vec![Yield { item: 2, full: 15 }],
    };
    let mut u = ResolverUnit::new(
        port(),
        Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, k),
        100_000,
    );
    u.add_working_fluid(100_000);
    u.add_samples(2);
    u
}

#[test]
fn place_once_and_retire_silences_client() {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        ..GridSpec::default()
    });
    let mut site = Site::new();
    let client = site.place_resolver([1, 2, 3], resolver()).unwrap();
    assert!(site.place_resolver([1, 2, 3], resolver()).is_none());
    assert!(site
        .place_collector([1, 2, 3], CollectorUnit::new(port(), 1))
        .is_none());
    assert_eq!(client.requests(0).len(), 1);
    assert!(client.next_event_ms(0).is_some());
    assert!(site.resolver([1, 2, 3]).is_some() && site.collector([1, 2, 3]).is_none());
    assert_eq!(site.remove([1, 2, 3], &mut grid), Some(0));
    assert!(client.requests(0).is_empty() && client.next_event_ms(0).is_none());
    assert!(site.is_empty());
    assert_eq!(site.remove([1, 2, 3], &mut grid), None);
}

#[test]
fn save_and_restore_round_trip() {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        ..GridSpec::default()
    });
    let mut site = Site::new();
    let mut c = site.place_resolver([0, 0, 0], resolver()).unwrap();
    site.place_collector([1, 0, 0], CollectorUnit::new(port(), 2))
        .unwrap();
    site.place_catalyst(
        [2, 0, 0],
        CatalystUnit::new(port(), Forge::new(1, 1, 5_000, 10_000), 50),
    )
    .unwrap();
    let tower = TowerSite::build(&mut grid, port(), 3, 7, ChargeMode::Any, 2);
    assert!(site.place_tower([3, 0, 0], tower));
    c.step(0, &[2_000]);
    c.step(300_000, &[2_000]);
    let saved = site.save();
    assert_eq!(saved.len(), 4);

    let mut other = Site::new();
    other.place_resolver([0, 0, 0], resolver()).unwrap();
    other
        .place_collector([1, 0, 0], CollectorUnit::new(port(), 1))
        .unwrap();
    other
        .place_catalyst(
            [2, 0, 0],
            CatalystUnit::new(port(), Forge::new(1, 1, 0, 10_000), 50),
        )
        .unwrap();
    other.place_tower(
        [3, 0, 0],
        TowerSite::build(&mut grid, port(), 3, 0, ChargeMode::Any, 2),
    );
    for (cell, k, bytes) in &saved {
        other.restore(*cell, *k, bytes).unwrap();
    }
    assert_eq!(other.save(), saved);
    assert_eq!(
        other
            .resolver([0, 0, 0])
            .unwrap()
            .unit
            .read()
            .unwrap()
            .snapshot(),
        saved[0].2
    );
    assert!(other.restore([0, 0, 0], kind::COLLECTOR, &[]).is_err());
    assert!(other.restore([9, 9, 9], kind::RESOLVER, &[]).is_err());
    let wrong = TowerSite::build(&mut grid, port(), 2, 0, ChargeMode::Any, 2);
    let mut s2 = Site::new();
    s2.place_tower([3, 0, 0], wrong);
    assert!(s2.restore([3, 0, 0], kind::TOWER, &[3]).is_err());
    assert!(s2.tower_mut([3, 0, 0]).is_some());
}

#[test]
fn removing_a_tower_returns_its_energy() {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        ..GridSpec::default()
    });
    let mut site = Site::new();
    site.place_tower(
        [0, 0, 0],
        TowerSite::build(&mut grid, port(), 1, 1_234, ChargeMode::Any, 2),
    );
    assert!(!site.record_client([0, 0, 0], 7));
    assert_eq!(site.remove([0, 0, 0], &mut grid), Some(1_234_000));
}

#[test]
fn remove_with_notifies_client_removal_once() {
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        ..GridSpec::default()
    });
    let mut site = Site::new();
    let cell = [2, 3, 4];
    let _client = site.place_resolver(cell, resolver()).unwrap();
    assert!(site.record_client(cell, 42));
    assert_eq!(site.client_id(cell), Some(42));
    let mut removed = Vec::new();
    assert_eq!(
        site.remove_with(cell, &mut grid, |id| removed.push(id)),
        Some(0)
    );
    assert_eq!(removed, vec![42]);
    assert_eq!(site.client_id(cell), None);
    assert_eq!(
        site.remove_with(cell, &mut grid, |id| removed.push(id)),
        None
    );
    assert_eq!(removed, vec![42]);
}
