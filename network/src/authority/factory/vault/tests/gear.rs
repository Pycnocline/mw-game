//! 盘和卡的联机操作。

use super::*;

fn slot_of(st: &AuthorityState, item: &str) -> u16 {
    let id = st.players.registry().id(item).unwrap();
    let core = st.players.core(ME).unwrap();
    let inv = &core.inv(mw_mod_player::Mode::Survival).inv;
    let at = inv
        .slots()
        .iter()
        .position(|s| s.is_some_and(|s| s.item == id));
    at.unwrap_or_else(|| panic!("背包里没有 {item}")) as u16
}

fn gear(st: &mut AuthorityState, n: u64, pos: [i32; 3], op: GearOp) -> bool {
    send_at(st, n, pos, VaultOp::Gear(op)).is_ok()
}

#[test]
fn disks_and_cards_move_with_their_contents_over_the_wire() {
    let (_dir, mut st) = server();
    let rack = [1, 1, 1];
    // 取盘：网络里的木板跟着盘走。
    assert!(gear(&mut st, 1, rack, GearOp::RackEject { bay: 0 }));
    assert_eq!(planks(&mut st), 0);
    assert!(
        !gear(&mut st, 2, rack, GearOp::RackEject { bay: 0 }),
        "盘架已空"
    );
    let insert = GearOp::RackInsert {
        slot: slot_of(&st, "vault_disk_1"),
        bay: 0,
        disk: Carried::default(),
    };
    assert!(gear(&mut st, 3, rack, insert));
    assert_eq!(planks(&mut st), 8);
    assert_eq!(bag(&st, "vault_disk_1"), 0);

    // 从装配台取卡再放回去，再用网络里没有空白卡时写卡被拒。
    let provider = [2, 2, 1];
    let eject = GearOp::CardEject { provider, card: 0 };
    assert!(gear(&mut st, 4, TERM, eject.clone()));
    assert!(!gear(&mut st, 5, TERM, eject));
    let back = GearOp::CardInsert {
        provider,
        card: 2,
        slot: slot_of(&st, "vault_rcard_asm"),
        stack: Carried::default(),
    };
    assert!(gear(&mut st, 6, TERM, back));
    assert_eq!(bag(&st, "vault_rcard_asm"), 0);
    let mut draft = DraftNames::default();
    draft.inputs[0] = Some(("plank".into(), 1));
    draft.inputs[3] = Some(("plank".into(), 1));
    let write = |blank| GearOp::CardWrite {
        draft: Box::new(draft.clone()),
        blank,
    };
    assert!(!gear(&mut st, 7, TERM, write(None)), "没有空白卡");
    let stage = st.players.plan_give(ME, "vault_rcard_blank", 2).unwrap();
    st.players.commit_stage(stage, 0);
    let slot = slot_of(&st, "vault_rcard_blank");
    assert!(gear(&mut st, 8, TERM, write(Some(slot))));
    assert_eq!(
        (bag(&st, "vault_rcard_blank"), bag(&st, "vault_rcard_asm")),
        (1, 1)
    );
}

#[test]
fn replaying_a_logged_disk_insert_needs_only_the_record() {
    let (_dir, mut st) = server();
    let items = st.players.registry();
    let mut disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
    disk.insert(items.id("plank").unwrap().0, 3);
    let carried = Carried::of(items, disk_stack(items, &disk).unwrap());
    let op = VaultOp::Gear(GearOp::RackInsert {
        slot: 0,
        bay: 1,
        disk: carried,
    });
    let part = st.vault_part([1, 1, 1], &op).unwrap();
    redo(&mut st, &part.name, &part.stage, part.post).unwrap();
    assert_eq!(planks(&mut st), 11);
}

#[test]
fn racks_holding_disks_cannot_be_broken_and_stay_loaded() {
    let (_dir, mut st) = server();
    let rack = [1, 1, 1];
    let host = st.factory.as_mut().unwrap();
    assert!(host.vault_holds(rack) && host.vault_holds([2, 2, 1]));
    assert!(!host.vault_holds(TERM));
    assert!(gear(&mut st, 1, rack, GearOp::RackEject { bay: 0 }));
    let host = st.factory.as_mut().unwrap();
    assert!(!host.vault_holds(rack));
    assert_eq!(host.vault_chunks(), Some([ChunkPos::new(0, 0, 0)].into()));
}
