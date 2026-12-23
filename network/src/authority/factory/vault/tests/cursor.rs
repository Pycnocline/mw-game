//! 直接存光标上拿着的那堆。

use super::*;

#[test]
fn storing_the_held_stack_takes_it_from_the_cursor() {
    let (_dir, mut st) = server();
    let held = VaultOp::Put {
        slot: mw_vault_host::VAULT_CURSOR,
        item: "plank".into(),
        qty: 2,
    };
    assert!(send(&mut st, 1, held.clone()).is_err(), "光标是空的");
    let key = mw_runtime::action::ResKey {
        item: "plank".into(),
        data: Vec::new(),
    };
    let pick = mw_mod_player::Op::SetCursor {
        from: None,
        to: Some((key, 3)),
    };
    let stage = st.players.plan(ME, pick, None).unwrap();
    st.players.commit_stage(stage, 0);
    send(&mut st, 2, held).unwrap();
    assert_eq!(planks(&mut st), 10);
    let core = st.players.core(ME).unwrap();
    let cursor = core.inv(mw_mod_player::Mode::Survival).cursor.0;
    assert_eq!(cursor.map(|s| s.count), Some(1));
}
