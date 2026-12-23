//! 服务端面件设置：贴面扣件、换件退旧扣新、取下退件、无件与满包整条拒绝。

use super::{cmd, send, state, ME};
use crate::authority::command::AuthorityCommand;
use crate::authority::state::AuthorityState;
use mw_mod_factory::Kind;

fn count(st: &AuthorityState, key: &str) -> u32 {
    let reg = st.players.registry();
    let Some(id) = reg.id(key) else { return 0 };
    let inv = st.players.core(ME).unwrap().active();
    [&inv.inv, &inv.pack]
        .into_iter()
        .flat_map(|i| i.slots().iter().flatten())
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum()
}

fn covers_at(st: &AuthorityState) -> Vec<String> {
    st.factory
        .as_ref()
        .unwrap()
        .state()
        .industry
        .config_of(super::POS)
        .into_iter()
        .filter(|l| l.starts_with("cover:"))
        .collect()
}

fn fill_bag(st: &mut AuthorityState) {
    let reg = st.players.registry();
    let stone = reg.id("stone").unwrap();
    let cap = reg.max_stack(stone);
    let len = st.players.core(ME).unwrap().active().inv.len();
    let pack_len = st.players.core(ME).unwrap().active().pack.len();
    let mut core = st.players.core(ME).unwrap().clone();
    let inv = core.active_mut();
    for i in 0..len {
        inv.inv.set(i, Some(mw_items::ItemStack::new(stone, cap)));
    }
    for i in 0..pack_len {
        inv.pack.set(i, Some(mw_items::ItemStack::new(stone, cap)));
    }
    st.players.state.insert(ME.0, core, 0);
}

#[test]
fn server_attach_replace_remove_and_reject_cover_cost() {
    let mut st = state(1);
    // 无面件被拒。
    assert!(send(
        &mut st,
        1,
        &cmd(Kind::Configure, "cover:0:push:push:0:copper_ore", 1, 0)
    )
    .is_err());
    assert!(covers_at(&st).is_empty());

    // 贴面扣一件。
    st.players.give(ME, "cover_push_t0", 1, 0).unwrap();
    st.players.give(ME, "cover_push_t1", 1, 0).unwrap();
    send(
        &mut st,
        2,
        &cmd(Kind::Configure, "cover:0:push:push:0:copper_ore", 1, 0),
    )
    .unwrap();
    assert_eq!(count(&st, "cover_push_t0"), 0);
    assert_eq!(count(&st, "cover_push_t1"), 1);
    assert_eq!(covers_at(&st), ["cover:0:push:push:0:copper_ore"]);

    // 换件退旧扣新。
    send(
        &mut st,
        3,
        &cmd(Kind::Configure, "cover:0:push:pull:1:copper_ore", 1, 0),
    )
    .unwrap();
    assert_eq!(count(&st, "cover_push_t0"), 1);
    assert_eq!(count(&st, "cover_push_t1"), 0);
    assert_eq!(covers_at(&st), ["cover:0:push:pull:1:copper_ore"]);

    // 缺新件时换件被拒，旧件不动。
    assert!(send(
        &mut st,
        4,
        &cmd(
            Kind::Configure,
            "cover:0:meter:push:keep:4:copper_ore",
            1,
            0
        )
    )
    .is_err());
    assert_eq!(count(&st, "cover_push_t0"), 1);
    assert_eq!(covers_at(&st), ["cover:0:push:pull:1:copper_ore"]);

    // 取下退还一件。
    send(&mut st, 5, &cmd(Kind::Configure, "cover:0:off", 1, 0)).unwrap();
    assert_eq!(count(&st, "cover_push_t1"), 1);
    assert!(covers_at(&st).is_empty());
}

#[test]
fn server_refuses_off_when_bag_is_full_and_refuses_out_of_reach() {
    let mut st = state(1);
    st.players.give(ME, "cover_meter", 1, 0).unwrap();
    send(
        &mut st,
        1,
        &cmd(
            Kind::Configure,
            "cover:2:meter:push:keep:4:copper_ore",
            1,
            0,
        ),
    )
    .unwrap();
    assert_eq!(count(&st, "cover_meter"), 0);
    fill_bag(&mut st);
    assert!(send(&mut st, 2, &cmd(Kind::Configure, "cover:2:off", 1, 0)).is_err());
    assert_eq!(covers_at(&st), ["cover:2:meter:push:keep:4:copper_ore"]);

    // 远距离同样被拒。
    let far = AuthorityCommand::Factory {
        pos: [super::POS.x + 20, super::POS.y, super::POS.z],
        kind: Kind::Configure.code(),
        item: "cover:2:off".into(),
        count: 1,
        expect_rev: 0,
    };
    assert!(send(&mut st, 3, &far).is_err());
}
