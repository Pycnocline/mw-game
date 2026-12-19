//! 共享回执账本的表隔离、生命周期和并发存档边界。
use mw_session::{
    Admit, Digest, LedgerConfig, OpId, OpTable, PlayerId, ReceiptLedger, SessionError,
};
use std::sync::{Arc, Barrier};

const A: PlayerId = PlayerId(1);
const B: PlayerId = PlayerId(2);
const D: Digest = Digest(7);

fn put(table: &mut OpTable, player: PlayerId, op: u64, bytes: &[u8]) {
    assert_eq!(table.admit(player, OpId(op), D), Admit::New);
    table.commit(player, OpId(op), bytes.to_vec()).unwrap();
}

fn replay(table: &mut OpTable, player: PlayerId, op: u64, bytes: &[u8]) {
    assert_eq!(
        table.admit(player, OpId(op), D),
        Admit::Replay(bytes.into())
    );
}

#[test]
fn equal_ranks_and_operation_numbers_have_independent_receipts_and_floors() {
    let ledger = ReceiptLedger::new(LedgerConfig::unbounded());
    let mut left = OpTable::with_ledger(16, ledger.clone(), 0);
    let mut right = OpTable::with_ledger(16, ledger.clone(), 0);
    put(&mut left, A, 1, b"one");
    put(&mut right, A, 1, b"other");
    assert_eq!(ledger.player_bytes(A), 8);
    replay(&mut left, A, 1, b"one");
    replay(&mut right, A, 1, b"other");

    left.ack(A, OpId(1));
    assert_eq!(ledger.total_bytes(), 5);
    assert_eq!(left.floor(A), OpId(2));
    assert_eq!(right.floor(A), OpId(1));
    replay(&mut right, A, 1, b"other");
    right.ack(A, OpId(1));
    assert_eq!(ledger.total_bytes(), 0);
}

#[test]
fn dropping_tables_releases_the_shared_body_only_after_its_last_cached_reference() {
    let ledger = ReceiptLedger::new(LedgerConfig {
        entry_overhead: 4,
        ..LedgerConfig::unbounded()
    });
    let mut left = OpTable::with_ledger(16, ledger.clone(), 0);
    let mut right = OpTable::with_ledger(16, ledger.clone(), 1);
    let body: Arc<[u8]> = vec![9; 64].into();
    for (table, player) in [(&mut left, A), (&mut right, B)] {
        assert_eq!(table.admit(player, OpId(1), D), Admit::New);
        table
            .commit_shared(player, OpId(1), vec![1, 2], body.clone())
            .unwrap();
    }
    assert_eq!(ledger.total_bytes(), 76);
    drop(left);
    assert_eq!(ledger.player_bytes(A), 0);
    assert_eq!(ledger.player_bytes(B), 70);
    assert_eq!(ledger.total_bytes(), 70);
    let Admit::Replay(in_flight) = right.admit(B, OpId(1), D) else {
        panic!("另一张表的回执应仍然可用");
    };
    drop(right);
    assert_eq!(ledger.player_bytes(B), 0);
    assert_eq!(ledger.total_bytes(), 0);
    assert!(Arc::ptr_eq(in_flight.body(), &body));
}

#[test]
fn oversized_receipt_only_retires_its_own_tables_prefix_for_that_player() {
    for (per_player, total) in [(96, 192), (192, 96)] {
        let ledger = ReceiptLedger::new(LedgerConfig {
            per_player,
            total,
            entry_overhead: 4,
        });
        let mut scenes = OpTable::with_ledger(16, ledger.clone(), 0);
        let mut commands = OpTable::with_ledger(16, ledger.clone(), 1);
        put(&mut scenes, A, 1, &[1; 6]);
        put(&mut commands, B, 1, &[2; 48]);
        put(&mut commands, A, 1, &[3; 8]);
        put(&mut commands, A, 4, &[4; 8]);
        // 载荷本身刚好等于较小的上限，算上条目开销后超限。
        put(&mut commands, A, 3, &[5; 96]);
        assert_eq!(ledger.player_bytes(A), 22);
        assert_eq!(ledger.player_bytes(B), 52);
        assert_eq!(ledger.total_bytes(), 74);
        for op in 1..=3 {
            assert_eq!(
                commands.admit(A, OpId(op), D),
                Admit::Stale { floor: OpId(4) }
            );
        }
        replay(&mut commands, A, 4, &[4; 8]);
        replay(&mut commands, B, 1, &[2; 48]);
        replay(&mut scenes, A, 1, &[1; 6]);
    }
}

#[test]
fn invalid_restore_cannot_evict_live_receipts_or_leave_partial_charges() {
    let ledger = ReceiptLedger::new(LedgerConfig {
        per_player: 32,
        total: 32,
        entry_overhead: 0,
    });
    let mut live = OpTable::with_ledger(16, ledger.clone(), 0);
    put(&mut live, A, 1, &[1; 32]);
    let mut saved = OpTable::new(16);
    put(&mut saved, A, 1, &[2; 32]);
    put(&mut saved, B, 1, &[3; 32]);
    let mut bytes = saved.to_bytes();
    let len = bytes.len();
    bytes.push(0);
    // 截断末条和尾部多字节都发生在完整解析首位玩家之后。
    for invalid in [&bytes[..len - 1], &bytes[..]] {
        assert!(matches!(
            OpTable::from_bytes_in(invalid, 16, ledger.clone(), 1),
            Err(SessionError::BadBytes(_))
        ));
        assert_eq!(ledger.evictions(), 0);
        assert_eq!(ledger.player_bytes(A), 32);
        assert_eq!(ledger.player_bytes(B), 0);
        assert_eq!(ledger.total_bytes(), 32);
        replay(&mut live, A, 1, &[1; 32]);
    }
}

#[test]
fn saving_while_another_table_evicts_commands_never_readmits_a_committed_operation() {
    let mut source = OpTable::new(128);
    for op in 1_u64..=128 {
        put(&mut source, A, op, &op.to_le_bytes());
    }
    let baseline = source.to_bytes();
    for _ in 0..16 {
        let ledger = ReceiptLedger::new(LedgerConfig {
            total: 1024,
            ..LedgerConfig::unbounded()
        });
        let commands = OpTable::from_bytes_in(&baseline, 128, ledger.clone(), 1).unwrap();
        let mut scenes = OpTable::with_ledger(16, ledger.clone(), 0);
        assert_eq!(scenes.admit(B, OpId(1), D), Admit::New);
        // A 占满 128 × 8 字节。B 的 256 字节会挤掉 A 最早的 32 条命令。
        let start = Barrier::new(2);
        let during = std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                scenes.commit(B, OpId(1), vec![0; 256]).unwrap();
            });
            start.wait();
            commands.to_bytes()
        });
        assert_eq!(ledger.player_bytes(A), 768);
        assert_eq!(ledger.player_bytes(B), 256);
        for (bytes, finished) in [(during, false), (commands.to_bytes(), true)] {
            let mut loaded = OpTable::from_bytes(&bytes, 128).unwrap();
            let floor = loaded.floor(A);
            if finished {
                assert_eq!(floor, OpId(33));
            }
            // 并发快照允许落在淘汰之前或之后。任何已执行命令都不能重新准入。
            assert!(floor <= OpId(33));
            for op in 1_u64..=128 {
                if op < floor.0 {
                    assert_eq!(loaded.admit(A, OpId(op), D), Admit::Stale { floor });
                } else {
                    replay(&mut loaded, A, op, &op.to_le_bytes());
                }
            }
        }
    }
}

#[test]
fn restore_interns_identical_results_without_merging_their_operation_ids() {
    let mut table = OpTable::new(16);
    for player in [A, B] {
        put(&mut table, player, 1, b"0123456789");
    }
    let ledger = ReceiptLedger::new(LedgerConfig {
        entry_overhead: 2,
        per_player: 12,
        total: 14,
    });
    let mut loaded = OpTable::from_bytes_in(&table.to_bytes(), 16, ledger.clone(), 1).unwrap();
    assert_eq!(ledger.shared_hits(), 1);
    assert_eq!(ledger.total_bytes(), 14);
    assert_eq!(ledger.player_bytes(B), 12);
    replay(&mut loaded, A, 1, b"0123456789");
    loaded.ack(A, OpId(1));
    assert_eq!(ledger.total_bytes(), 12);
    replay(&mut loaded, B, 1, b"0123456789");
}

#[test]
fn window_replacement_never_temporarily_evicts_a_different_player() {
    let ledger = ReceiptLedger::new(LedgerConfig {
        total: 9,
        ..LedgerConfig::unbounded()
    });
    let mut t = OpTable::with_ledger(1, ledger.clone(), 0);
    put(&mut t, A, 1, b"123456");
    put(&mut t, B, 1, b"abc");
    let before = ledger.stats();
    put(&mut t, B, 2, b"def");
    replay(&mut t, A, 1, b"123456");
    assert_eq!(t.admit(B, OpId(1), D), Admit::Stale { floor: OpId(2) });
    let after = ledger.stats();
    assert_eq!(after.evictions - before.evictions, 0);
    assert_eq!(after.hits - before.hits, 1);
    assert_eq!(after.stale - before.stale, 1);
    assert_eq!(after.locks - before.locks, 1);
    assert_eq!(after.bytes, 9);
}

#[test]
fn exact_sixteen_mib_accepts_three_worst_case_scene_replies() {
    let ledger = ReceiptLedger::new(LedgerConfig::default());
    let mut t = OpTable::with_ledger(16, ledger.clone(), 0);
    let bytes = 32 + 4 * ((1 << 20) + 4);
    let head = 80;
    let body: Arc<[u8]> = vec![0; bytes].into();
    for op in 1..=16 {
        assert_eq!(t.admit(A, OpId(op), D), Admit::New);
        t.commit_shared(A, OpId(op), vec![0; head], body.clone())
            .unwrap();
        assert!(ledger.player_bytes(A) <= 16 << 20);
    }
    assert_eq!(ledger.player_bytes(A), 3 * (bytes + head + 48));
    assert_eq!(ledger.total_bytes(), bytes + 3 * (head + 48));
    assert_eq!(t.floor(A), OpId(14));
    assert!(matches!(t.admit(A, OpId(13), D), Admit::Stale { .. }));
    assert!(matches!(t.admit(A, OpId(14), D), Admit::Replay(_)));
}
