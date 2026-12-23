//! 区块锚确定性、多维度隔离、存读档往返与损坏拒收集成测试。

use mw_mod_power::{AnchorState, ChunkAnchors, CHUNK_ANCHOR_VERSION};
use mw_world::{BlockPos, LoadTickets};

const DIM: &str = "overworld";

#[test]
fn pause_step_rate_20hz_vs_60hz_and_threads_produce_identical_results() {
    fn simulate(step_ms: u64, pause_ms: u64) -> (Vec<u8>, Vec<u8>) {
        let mut tickets = LoadTickets::default();
        let mut anchors = ChunkAnchors::new();
        let pos = BlockPos::new(0, 0, 0);
        anchors.place(DIM, pos, 5, 0, true, &mut tickets).unwrap();
        let mut t = 0u64;
        while t < 90_000 {
            let next = (t + step_ms).min(90_000);
            let powered = !(10_000..80_000).contains(&next);
            // 模拟暂停：游戏时刻不变时连续推进两次，宽限不得消耗。
            if next == pause_ms {
                anchors.sync_dimension(DIM, next, &mut tickets, |_| powered);
                anchors.sync_dimension(DIM, next, &mut tickets, |_| powered);
            }
            anchors.sync_dimension(DIM, next, &mut tickets, |_| powered);
            t = next;
        }
        // 时钟回退不倒退宽限。
        anchors.sync_dimension(DIM, 50_000, &mut tickets, |_| false);
        assert_eq!(anchors.last_now_ms(), 90_000);
        (anchors.save(), tickets.encode())
    }

    let base_20 = simulate(50, 30_000);
    let base_60 = simulate(16, 30_000);
    assert_eq!(base_20, base_60);

    let mut handles = Vec::new();
    for step in [16u64, 25, 50, 100] {
        handles.push(std::thread::spawn(move || simulate(step, 30_000)));
    }
    for h in handles {
        assert_eq!(h.join().unwrap(), base_20);
    }
}

#[test]
fn save_restore_roundtrip_and_corruption_checks() {
    let mut tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let powered_pos = BlockPos::new(0, 0, 0);
    let grace_pos = BlockPos::new(160, 0, 0);
    let expired_pos = BlockPos::new(320, 0, 0);

    anchors
        .place(DIM, powered_pos, 1, 0, true, &mut tickets)
        .unwrap();
    anchors
        .place(DIM, grace_pos, 2, 0, true, &mut tickets)
        .unwrap();
    anchors
        .place(DIM, expired_pos, 3, 0, true, &mut tickets)
        .unwrap();

    // expired_pos 在 t=0 断电，t=60_000 失效；grace_pos 在 t=30_000 断电，t=60_000 时剩余 30s。
    anchors.sync_dimension(DIM, 0, &mut tickets, |a| a.pos != expired_pos);
    anchors.sync_dimension(DIM, 30_000, &mut tickets, |a| a.pos == powered_pos);
    anchors.sync_dimension(DIM, 60_000, &mut tickets, |a| a.pos == powered_pos);

    let saved = anchors.save();
    let saved_tickets = tickets.encode();
    let mut restored = ChunkAnchors::restore(&saved).unwrap();
    let mut restored_tickets = LoadTickets::decode(&saved_tickets).unwrap();
    assert_eq!(restored, anchors);
    assert_eq!(
        restored
            .get(DIM, grace_pos)
            .unwrap()
            .remaining_grace_ms(60_000),
        Some(30_000)
    );
    assert_eq!(
        restored.get(DIM, expired_pos).unwrap().state,
        AnchorState::Expired
    );
    assert_eq!(restored.snapshot(60_000).len(), 3);

    // 继续推进至 t=90_000，读档实例与连续运行实例完全一致。
    anchors.sync_dimension(DIM, 90_000, &mut tickets, |a| a.pos == powered_pos);
    restored.sync_dimension(DIM, 90_000, &mut restored_tickets, |a| a.pos == powered_pos);
    assert_eq!(restored.save(), anchors.save());
    assert_eq!(restored_tickets.encode(), tickets.encode());
    assert_eq!(
        restored.get(DIM, grace_pos).unwrap().state,
        AnchorState::Expired
    );

    // 若外部丢掉某张票，reconcile_dimension 会保留宽限起始时刻重新补票。
    let mut fresh = ChunkAnchors::restore(&saved).unwrap();
    let mut empty_tickets = LoadTickets::default();
    fresh.reconcile_dimension(DIM, 60_000, &mut empty_tickets);
    assert_eq!(
        fresh.get(DIM, grace_pos).unwrap().state,
        AnchorState::Grace {
            unpowered_since_ms: 30_000
        }
    );

    // 坏魔数、坏版本、截断、尾随多余字节均被拒绝。
    let mut bad_magic = saved.clone();
    bad_magic[4] = b'X';
    assert!(ChunkAnchors::restore(&bad_magic).is_err());

    let mut bad_ver = saved.clone();
    let v_off = 4 + 4;
    bad_ver[v_off..v_off + 4].copy_from_slice(&(CHUNK_ANCHOR_VERSION + 1).to_le_bytes());
    assert!(ChunkAnchors::restore(&bad_ver).is_err());

    assert!(ChunkAnchors::restore(&saved[..saved.len() - 1]).is_err());
    let mut trailing = saved.clone();
    trailing.push(0);
    assert!(ChunkAnchors::restore(&trailing).is_err());
}

#[test]
fn dimensions_stay_isolated_and_overlapping_anchors_deduplicate_budget() {
    let mut overworld_tickets = LoadTickets::default();
    let mut other_tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let pos_a = BlockPos::new(0, 0, 0);
    let pos_b = BlockPos::new(16, 0, 0);

    anchors
        .place(DIM, pos_a, 4, 0, true, &mut overworld_tickets)
        .unwrap();
    anchors
        .place(DIM, pos_b, 4, 0, true, &mut overworld_tickets)
        .unwrap();
    // 两台相邻区块锚重叠 2×3×3 = 18 块，去重后合计 36 块而非 54 块。
    assert_eq!(overworld_tickets.player_chunk_count(4), 36);

    anchors
        .place("cavern", pos_a, 4, 0, true, &mut other_tickets)
        .unwrap();
    // 两个维度各自的 LoadTickets 独立从 1 分配票号，跨维度同号 save/restore 不得误判冲突。
    assert_eq!(anchors.get(DIM, pos_a).unwrap().ticket_id, Some(1));
    assert_eq!(anchors.get("cavern", pos_a).unwrap().ticket_id, Some(1));
    assert_eq!(ChunkAnchors::restore(&anchors.save()).unwrap(), anchors);

    assert_eq!(anchors.list_in_dimension(DIM).count(), 2);
    assert_eq!(anchors.list_in_dimension("cavern").count(), 1);
    assert_eq!(anchors.list().count(), 3);

    // 推进 overworld 至 120_000 ms，不应污染低时钟维度 cavern（1_000 ms）。
    anchors.sync_dimension(DIM, 1_000, &mut overworld_tickets, |_| false);
    anchors.sync_dimension(DIM, 120_000, &mut overworld_tickets, |_| false);
    assert_eq!(overworld_tickets.world_chunk_count(), 0);
    assert_eq!(anchors.dimension_now_ms(DIM), 120_000);
    assert_eq!(anchors.dimension_now_ms("cavern"), 0);

    anchors.sync_dimension("cavern", 1_000, &mut other_tickets, |_| false);
    anchors.sync_dimension("cavern", 1_050, &mut other_tickets, |_| false);
    assert_eq!(anchors.dimension_now_ms("cavern"), 1_050);
    assert_eq!(other_tickets.world_chunk_count(), 27);
    assert_eq!(
        anchors.get("cavern", pos_a).unwrap().state,
        AnchorState::Grace {
            unpowered_since_ms: 1_000
        }
    );
    assert_eq!(ChunkAnchors::restore(&anchors.save()).unwrap(), anchors);
}

#[test]
fn reconcile_preserves_waiting_budget_and_recovers_when_freed() {
    use mw_world::{ChunkPos, TicketSource};

    let mut tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let pos = BlockPos::new(0, 0, 0);
    let p1 = BlockPos::new(160, 0, 0);
    let p2 = BlockPos::new(320, 0, 0);

    anchors.place(DIM, pos, 9, 0, true, &mut tickets).unwrap();
    anchors.place(DIM, p1, 9, 0, true, &mut tickets).unwrap();
    anchors.sync_dimension(DIM, 1_000, &mut tickets, |a| a.pos != pos);
    anchors.sync_dimension(DIM, 61_000, &mut tickets, |a| a.pos != pos);
    assert_eq!(anchors.get(DIM, pos).unwrap().state, AnchorState::Expired);

    let filler = tickets
        .add(
            TicketSource::Internal,
            9,
            ChunkPos::new(p2.x / 16, 0, 0),
            1,
            1,
            None,
            61_000,
        )
        .unwrap();
    anchors.sync_dimension(DIM, 62_000, &mut tickets, |_| true);
    let expected_state = anchors.get(DIM, pos).unwrap().state.clone();
    assert!(matches!(expected_state, AnchorState::WaitingBudget { .. }));

    // 预算仍满时 reconcile_dimension 必须保留 WaitingBudget 与原原因，不能覆盖为 Expired。
    anchors.reconcile_dimension(DIM, 63_000, &mut tickets);
    assert_eq!(anchors.get(DIM, pos).unwrap().state, expected_state);

    // 预算释放后 reconcile_dimension 自动恢复为 Powered。
    tickets.remove(filler.id);
    anchors.reconcile_dimension(DIM, 64_000, &mut tickets);
    assert_eq!(anchors.get(DIM, pos).unwrap().state, AnchorState::Powered);
    assert!(anchors.get(DIM, pos).unwrap().is_ticket_active());
}
