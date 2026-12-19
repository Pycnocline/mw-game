//! 回执字节账本：按玩家与全服限量，淘汰只提高下界、不丢去重。
use mw_session::*;
use std::sync::Arc;

const D: Digest = Digest(1);
const A: PlayerId = PlayerId(1);
const B: PlayerId = PlayerId(2);

fn cfg(per_player: usize, total: usize) -> LedgerConfig {
    LedgerConfig {
        per_player,
        total,
        entry_overhead: 0,
    }
}

fn put(t: &mut OpTable, p: PlayerId, op: u64, bytes: usize) {
    assert_eq!(t.admit(p, OpId(op), D), Admit::New);
    t.commit(p, OpId(op), vec![op as u8; bytes]).unwrap();
}

#[test]
fn per_player_cap_evicts_oldest_and_raises_the_floor() {
    let ledger = ReceiptLedger::new(cfg(300, usize::MAX));
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    for op in 1..=3 {
        put(&mut t, A, op, 100);
    }
    assert_eq!(ledger.player_bytes(A), 300);
    put(&mut t, A, 4, 100);
    assert_eq!(ledger.player_bytes(A), 300, "超限后淘汰到上限以内");
    assert_eq!(ledger.evictions(), 1);
    // 被淘汰的操作号重发：不重新执行，返回已退役。
    assert_eq!(t.admit(A, OpId(1), D), Admit::Stale { floor: OpId(2) });
    assert!(matches!(t.admit(A, OpId(2), D), Admit::Replay(_)));
    assert_eq!(t.floor(A), OpId(2));
}

#[test]
fn global_cap_evicts_the_largest_holder_first() {
    let ledger = ReceiptLedger::new(cfg(usize::MAX, 500));
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    put(&mut t, A, 1, 100);
    put(&mut t, B, 1, 100);
    put(&mut t, B, 2, 200);
    put(&mut t, A, 2, 100);
    assert_eq!(ledger.total_bytes(), 500);
    put(&mut t, B, 3, 100);
    assert!(ledger.total_bytes() <= 500);
    assert_eq!(t.admit(B, OpId(1), D), Admit::Stale { floor: OpId(2) });
    assert!(
        matches!(t.admit(A, OpId(1), D), Admit::Replay(_)),
        "占用较少的玩家不受影响"
    );
}

#[test]
fn scene_receipts_go_before_command_receipts_and_op_spaces_are_separate() {
    let ledger = ReceiptLedger::new(cfg(usize::MAX, 300));
    let mut scene = OpTable::with_ledger(16, ledger.clone(), 0);
    let mut command = OpTable::with_ledger(128, ledger.clone(), 1);
    put(&mut command, A, 1, 100);
    put(&mut scene, A, 1, 100);
    put(&mut scene, A, 2, 100);
    put(&mut scene, A, 3, 100);
    assert!(ledger.total_bytes() <= 300);
    assert!(
        matches!(command.admit(A, OpId(1), D), Admit::Replay(_)),
        "命令回执最后才淘汰"
    );
    assert_eq!(scene.admit(A, OpId(1), D), Admit::Stale { floor: OpId(2) });
    assert_eq!(command.floor(A), OpId(1), "两个服务的下界互不影响");
}

#[test]
fn one_oversized_receipt_is_retired_at_once_and_clears_older_ones() {
    let ledger = ReceiptLedger::new(cfg(300, usize::MAX));
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    put(&mut t, A, 1, 100);
    put(&mut t, A, 2, 100);
    put(&mut t, A, 3, 1_000);
    assert_eq!(ledger.total_bytes(), 0, "下界以内的旧回执一并删除并扣账");
    for op in 1..=3 {
        assert!(matches!(t.admit(A, OpId(op), D), Admit::Stale { .. }));
    }
    assert_eq!(t.floor(A), OpId(4));
    assert_eq!(t.admit(A, OpId(4), D), Admit::New);
}

#[test]
fn shared_body_is_charged_once_globally_and_in_full_per_player() {
    let ledger = ReceiptLedger::new(cfg(usize::MAX, usize::MAX));
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    let body: Arc<[u8]> = Arc::from(vec![9u8; 1_000]);
    for p in [A, B] {
        assert_eq!(t.admit(p, OpId(1), D), Admit::New);
        t.commit_shared(p, OpId(1), vec![0; 10], body.clone())
            .unwrap();
    }
    assert_eq!(ledger.player_bytes(A), 1_010);
    assert_eq!(ledger.player_bytes(B), 1_010);
    assert_eq!(ledger.total_bytes(), 1_020, "回复体全服只计一次");
    assert_eq!(ledger.shared_hits(), 1);
    t.ack(A, OpId(1));
    assert_eq!(ledger.total_bytes(), 1_010, "最后一个引用释放时才扣回复体");
    t.ack(B, OpId(1));
    assert_eq!(ledger.total_bytes(), 0);
}

#[test]
fn replay_returns_the_original_payload_even_after_the_receipt_is_evicted() {
    let ledger = ReceiptLedger::new(cfg(150, usize::MAX));
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    put(&mut t, A, 1, 100);
    let Admit::Replay(receipt) = t.admit(A, OpId(1), D) else {
        panic!("expected replay");
    };
    put(&mut t, A, 2, 100);
    assert_eq!(t.admit(A, OpId(1), D), Admit::Stale { floor: OpId(2) });
    assert_eq!(
        receipt.to_bytes(),
        vec![1u8; 100],
        "已取出的回执不受淘汰影响"
    );
}

#[test]
fn saved_state_keeps_the_floor_and_restore_respects_the_budget() {
    let ledger = ReceiptLedger::new(cfg(250, usize::MAX));
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    for op in 1..=4 {
        put(&mut t, A, op, 100);
    }
    let bytes = t.to_bytes();
    let tight = ReceiptLedger::new(cfg(150, usize::MAX));
    let mut r = OpTable::from_bytes_in(&bytes, 16, tight.clone(), 0).unwrap();
    assert!(tight.player_bytes(A) <= 150);
    for op in 1..=2 {
        assert!(
            matches!(r.admit(A, OpId(op), D), Admit::Stale { .. }),
            "{op}"
        );
    }
    assert!(matches!(r.admit(A, OpId(4), D), Admit::Replay(_)));
    // 恢复后下界不低于保存时的下界，再保存再恢复仍然一致。
    let again = OpTable::from_bytes(&r.to_bytes(), 16).unwrap();
    assert_eq!(again.floor(A), r.floor(A));
}

#[test]
fn retired_never_decreases() {
    let ledger = ReceiptLedger::new(cfg(150, usize::MAX));
    let mut t = OpTable::with_ledger(16, ledger, 0);
    let mut last = t.floor(A);
    for op in 1..=12 {
        put(&mut t, A, op, 100);
        let now = t.floor(A);
        assert!(now >= last);
        last = now;
    }
    t.ack(A, OpId(3));
    assert!(t.floor(A) >= last, "较小的确认不会降低下界");
}
