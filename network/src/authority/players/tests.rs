//! 玩家表的单元测试。

use super::*;

fn players() -> Players {
    Players::new(Arc::new(mw_sandbox::builtin().unwrap().0), Arc::default())
}

#[test]
fn give_changes_revision_and_rejects_unknown_or_missing_player() {
    let mut p = players();
    let id = PlayerId(1);
    assert!(p.give(id, "stone", 1, 0).is_err(), "not admitted");
    p.admit(id, None, [0.0; 3], 0);
    let r0 = p.rev(id);
    let r1 = p.give(id, "base:stone", 5, 10).unwrap();
    assert!(r1 > r0);
    assert!(p.give(id, "base:nothing", 1, 11).is_err());
    assert!(p.give(id, "stone", 0, 12).is_err());
    assert_eq!(p.rev(id), r1, "rejections leave state untouched");
    assert!(p.core(id).is_some());
}

#[test]
fn full_inventory_rejects_whole_give() {
    let mut p = players();
    let id = PlayerId(1);
    p.admit(id, None, [0.0; 3], 0);
    let rev = p.rev(id);
    assert!(p.give(id, "stone", 1_000_000, 1).is_err());
    assert_eq!(p.rev(id), rev);
}

#[test]
fn dirty_tracks_saves_and_revision_never_regresses_after_reload() {
    let mut p = players();
    let id = PlayerId(1);
    p.admit(id, None, [0.0; 3], 0);
    assert_eq!(p.dirty().len(), 1, "new player needs a first save");
    p.give(id, "stone", 1, 1).unwrap();
    let dirty = p.dirty();
    let saved_rev = dirty[0].0.revision;
    p.mark_saved(&dirty);
    assert!(p.dirty().is_empty());

    let mut q = players();
    q.admit(id, Some(dirty[0].0.clone()), [0.0; 3], 0);
    assert!(q.dirty().is_empty(), "loaded shard is not dirty");
    q.give(id, "stone", 1, 2).unwrap();
    assert!(q.dirty()[0].0.revision > saved_rev);
}
