//! 锁记录的独立存档与所有者窗口边界。
use mw_mod_containers::{Access, Locks, MAX_PLAYERS};

#[test]
fn owner_ids_are_not_truncated_and_window_metadata_is_private() {
    let owner = (1u64 << 32) + 10;
    let mut row = Access::placed(owner);
    assert!(row.install(owner, true));
    assert!(!row.allows(10));
    assert!(!row.edit(10, false, 9, true));
    assert!(!row.edit(owner, true, 8, true));
    assert!(!row.edit(owner, false, 0, true));
    for id in 1..=MAX_PLAYERS {
        assert!(row.edit(owner, false, id as u32, true));
    }
    assert!(!row.edit(owner, false, 9999, true));
    let raw = vec![3, 0, 0, 0, 0];
    assert_eq!(row.owner_window(raw.clone(), 1), raw);
    let packed = row.owner_window(raw.clone(), owner);
    assert_eq!(
        Access::window(&packed).unwrap(),
        (Some(row), raw.as_slice())
    );
}

#[test]
fn damaged_saves_cannot_silently_open_a_locked_container() {
    let mut locks = Locks::default();
    let mut row = Access::placed(33);
    assert!(row.install(33, true));
    assert!(row.edit(33, false, 7, true));
    locks.set([1, 2, 3], Some(row.into()));
    let bytes = locks.encode().unwrap();
    for n in 0..bytes.len() {
        assert!(Locks::decode(&bytes[..n]).is_err());
    }
    let mut damaged = bytes.clone();
    *damaged.last_mut().unwrap() |= 1;
    assert!(Locks::decode(&damaged).is_err());
    let mut duplicate = bytes.clone();
    duplicate[1] = 2;
    duplicate.extend(&bytes[5..]);
    assert!(Locks::decode(&duplicate).is_err());
    let restored = Locks::decode(&bytes).unwrap();
    assert!(restored.allows([1, 2, 3], 7));
    assert!(!restored.allows([1, 2, 3], 8));
    assert!(restored.allows([1, 2, 4], 8));
}
