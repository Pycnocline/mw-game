//! 玩家归属、安装与回收守恒、越权和日志绝对写入。

mod basekit;
use basekit::{terrain::STONE, World, AHEAD, ME, OTHER};
use mw_actions::{base::locks::*, Action, ContainerOp, LOOK_NONE};
use mw_mod_containers::{Containers, ContainersStage, Locks};
use mw_runtime::action::Stage;

const AT: [i32; 3] = [0, 65, 1];
fn op(kind: u8, count: u32) -> Action {
    Action::Container {
        pos: AT,
        op: ContainerOp {
            kind,
            slot: 0,
            count,
        },
    }
}

#[test]
fn locks_survive_log_replay_and_deny_even_an_open_window_after_revocation() {
    let mut w = World::new();
    w.join(ME, &[("chest", 1), ("container_lock", 1)]);
    w.join(OTHER, &[("dirt", 3)]);
    w.put_block(AHEAD, STONE);
    let mut replay = Containers::new(w.reg.clone());
    let mut run = |w: &mut World, who, action| {
        let req = w.request(who, action);
        let result = w.exec(&req);
        if let Ok(out) = &result {
            let raw = out.stages.containers.encode();
            let restored = ContainersStage::decode(&raw).unwrap();
            mw_mod_containers::commit(&mut replay, restored, 0);
            assert_eq!(
                replay.locks.encode().unwrap(),
                w.chests.locks.encode().unwrap()
            );
        }
        result
    };
    run(
        &mut w,
        ME,
        Action::UseBlock {
            pos: AHEAD,
            face: 5,
            hand: 0,
            look: LOOK_NONE,
        },
    )
    .unwrap();
    assert_eq!(w.chests.locks.get(AT).unwrap().owner(), ME);
    w.put_chest(AT, &[]);
    assert!(run(&mut w, OTHER, op(INSTALL, 1)).is_err());
    let lock = run(&mut w, ME, op(INSTALL, 1)).unwrap();
    lock.ledger.check_conservation(&[]).unwrap();
    assert_eq!(w.count_in_inv(ME, "container_lock"), 0);
    assert!(run(&mut w, OTHER, op(1, 1)).is_err());
    assert!(run(&mut w, OTHER, op(GRANT_PLAYER, 2)).is_err());
    run(&mut w, ME, op(GRANT_PLAYER, 2)).unwrap();
    run(&mut w, OTHER, op(1, 2)).unwrap();
    assert!(run(&mut w, OTHER, op(UNINSTALL, 1)).is_err());
    assert!(run(&mut w, OTHER, Action::Break { pos: AT, face: 0 }).is_err());
    run(&mut w, ME, op(REVOKE_PLAYER, 2)).unwrap();
    assert!(run(&mut w, OTHER, op(0, 2)).is_err());
    run(&mut w, ME, op(GRANT_DEVICE, 2)).unwrap();
    let locks = Locks::decode(&w.chests.locks.encode().unwrap()).unwrap();
    assert!(locks.get(AT).unwrap().device(2));
    assert!(!locks.allows(AT, OTHER));
    run(&mut w, ME, op(UNINSTALL, 1)).unwrap();
    assert_eq!(w.count_in_inv(ME, "container_lock"), 1);
    run(&mut w, OTHER, op(0, 2)).unwrap();
    run(&mut w, ME, Action::Break { pos: AT, face: 0 }).unwrap();
    assert!(w.chests.locks.get(AT).is_none());
}
