//! 区块锚机制集成测试：覆盖开票/撤票、60 秒断电宽限边界、宽限内复电与预算上限拒绝。

use mw_mod_power::{
    AnchorError, AnchorState, ChunkAnchors, CHUNK_ANCHOR_GRACE_MS, CHUNK_ANCHOR_RADIUS_H,
    CHUNK_ANCHOR_RADIUS_V, LOCAL_OWNER_ID,
};
use mw_world::{coord, BlockPos, ChunkPos, Coord, LoadTickets, TicketBudget, TicketSource};

const DIM: &str = "overworld";

#[test]
fn place_opens_3x3x3_ticket_and_remove_revokes_immediately() {
    let mut tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let pos = BlockPos::new(16, 32, -17);

    let anchor = anchors
        .place(DIM, pos, LOCAL_OWNER_ID, 1_000, true, &mut tickets)
        .unwrap();
    assert_eq!(anchor.state, AnchorState::Powered);
    assert!(anchor.is_ticket_active());
    assert_eq!(anchor.remaining_grace_ms(1_000), None);
    assert_eq!(tickets.world_chunk_count(), 27);
    assert_eq!(tickets.player_chunk_count(LOCAL_OWNER_ID), 27);

    let ticket = tickets.get(anchor.ticket_id.unwrap()).unwrap();
    assert_eq!(ticket.source, TicketSource::Internal);
    assert_eq!(ticket.owner, LOCAL_OWNER_ID);
    assert_eq!(ticket.center, pos.chunk());
    assert_eq!(ticket.radius_h, CHUNK_ANCHOR_RADIUS_H);
    assert_eq!(ticket.radius_v, CHUNK_ANCHOR_RADIUS_V);
    assert_eq!(ticket.expires_at_ms, None);
    assert!(tickets.is_forced(ChunkPos::new(0, 1, -3)));
    assert!(!tickets.is_forced(ChunkPos::new(3, 2, -2)));

    // 重复放置同坐标与保留所有者 0、空维度、越界坐标均被拒绝。
    assert!(matches!(
        anchors.place(DIM, pos, LOCAL_OWNER_ID, 1_000, true, &mut tickets),
        Err(AnchorError::AlreadyExists { .. })
    ));
    assert!(matches!(
        anchors.place(DIM, BlockPos::new(0, 0, 0), 0, 1_000, true, &mut tickets),
        Err(AnchorError::InvalidOwner)
    ));
    assert!(matches!(
        anchors.place("", BlockPos::new(0, 0, 0), 2, 1_000, true, &mut tickets),
        Err(AnchorError::EmptyDimension)
    ));
    assert!(matches!(
        anchors.place(
            DIM,
            BlockPos::new(Coord::MIN, 0, 0),
            2,
            1_000,
            true,
            &mut tickets
        ),
        Err(AnchorError::OutOfBounds(_))
    ));

    // 拆除立即撤票并释放预算。
    let removed = anchors.remove(DIM, pos, &mut tickets).unwrap();
    assert_eq!(removed.ticket_id, anchor.ticket_id);
    assert!(anchors.is_empty());
    assert_eq!(tickets.world_chunk_count(), 0);
    assert!(matches!(
        anchors.remove(DIM, pos, &mut tickets),
        Err(AnchorError::NotFound { .. })
    ));
}

#[test]
fn grace_boundary_59999_alive_60000_expired_and_power_recovery() {
    let mut tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let pos = BlockPos::new(0, 0, 0);

    anchors
        .place(DIM, pos, 7, 10_000, true, &mut tickets)
        .unwrap();
    let changes = anchors.sync_dimension(DIM, 10_000, &mut tickets, |_| false);
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].after,
        AnchorState::Grace {
            unpowered_since_ms: 10_000
        }
    );

    // 断电 59_999 ms：票据仍有效，宽限剩余 1 ms。
    let at_59999 = 10_000 + CHUNK_ANCHOR_GRACE_MS - 1;
    let changes = anchors.sync_dimension(DIM, at_59999, &mut tickets, |_| false);
    assert!(changes.is_empty());
    assert_eq!(tickets.expire(at_59999).len(), 0);
    assert_eq!(tickets.world_chunk_count(), 27);
    let a = anchors.get(DIM, pos).unwrap();
    assert_eq!(a.remaining_grace_ms(at_59999), Some(1));
    assert!(a.is_ticket_active());

    // 断电满 60_000 ms：票据撤销，预算释放，状态进入 Expired。
    let at_60000 = 10_000 + CHUNK_ANCHOR_GRACE_MS;
    let changes = anchors.sync_dimension(DIM, at_60000, &mut tickets, |_| false);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].after, AnchorState::Expired);
    assert_eq!(changes[0].ticket_id, None);
    assert_eq!(tickets.world_chunk_count(), 0);
    assert!(!anchors.get(DIM, pos).unwrap().is_ticket_active());

    // 失效后复电：自动重新申请加载票恢复 Powered。
    let changes = anchors.sync_dimension(DIM, at_60000 + 5_000, &mut tickets, |_| true);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].after, AnchorState::Powered);
    assert!(changes[0].ticket_id.is_some());
    assert_eq!(tickets.world_chunk_count(), 27);
}

#[test]
fn power_return_during_grace_clears_countdown_without_dropping_ticket() {
    let mut tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let pos = BlockPos::new(0, 0, 0);

    let initial = anchors.place(DIM, pos, 3, 0, true, &mut tickets).unwrap();
    let original_id = initial.ticket_id.unwrap();

    anchors.sync_dimension(DIM, 5_000, &mut tickets, |_| false);
    assert_eq!(
        anchors.get(DIM, pos).unwrap().remaining_grace_ms(35_000),
        Some(30_000)
    );

    // 宽限期内复电：票编号不变、到期时间清为 None、宽限清零。
    anchors.sync_dimension(DIM, 35_000, &mut tickets, |_| true);
    let recovered = anchors.get(DIM, pos).unwrap();
    assert_eq!(recovered.state, AnchorState::Powered);
    assert_eq!(recovered.ticket_id, Some(original_id));
    assert_eq!(recovered.remaining_grace_ms(100_000), None);
    assert_eq!(tickets.get(original_id).unwrap().expires_at_ms, None);
}

#[test]
fn budget_limits_reject_place_atomically_and_block_recovery() {
    // 1. 服务端单玩家默认 64 上限：2 台互不重叠锚占 54 块，第 3 台需要 81 块被拒绝。
    let mut player_tickets = LoadTickets::new(TicketBudget::default());
    let mut anchors = ChunkAnchors::new();
    let p1 = BlockPos::new(0, 0, 0);
    let p2 = BlockPos::new(160, 0, 0);
    let p3 = BlockPos::new(320, 0, 0);

    anchors
        .place(DIM, p1, 9, 0, true, &mut player_tickets)
        .unwrap();
    anchors
        .place(DIM, p2, 9, 0, true, &mut player_tickets)
        .unwrap();
    assert_eq!(player_tickets.player_chunk_count(9), 54);

    let err = anchors
        .place(DIM, p3, 9, 0, true, &mut player_tickets)
        .unwrap_err();
    assert!(matches!(err, AnchorError::Ticket(_)));
    assert!(anchors.get(DIM, p3).is_none());
    assert_eq!(player_tickets.player_chunk_count(9), 54);

    // p1 断电失效后，外部票据占满该玩家预算；复电时进入 WaitingBudget 并保留原因。
    anchors.sync_dimension(DIM, 1_000, &mut player_tickets, |a| a.pos != p1);
    anchors.sync_dimension(DIM, 61_000, &mut player_tickets, |a| a.pos != p1);
    assert_eq!(anchors.get(DIM, p1).unwrap().state, AnchorState::Expired);
    let filler = player_tickets
        .add(
            TicketSource::Internal,
            9,
            ChunkPos::new(20, 0, 0),
            1,
            1,
            None,
            61_000,
        )
        .unwrap();
    anchors.sync_dimension(DIM, 62_000, &mut player_tickets, |_| true);
    match &anchors.get(DIM, p1).unwrap().state {
        AnchorState::WaitingBudget { reason } => assert!(reason.contains("64")),
        other => panic!("期望 WaitingBudget，实际 {other:?}"),
    }
    // 释放预算后下次推进自动恢复。
    player_tickets.remove(filler.id);
    anchors.sync_dimension(DIM, 63_000, &mut player_tickets, |_| true);
    assert_eq!(anchors.get(DIM, p1).unwrap().state, AnchorState::Powered);

    // 2. 世界默认 256 上限：9 台互不重叠（不同玩家）占 243 块，第 10 台需要 270 块被拒绝。
    let mut world_tickets = LoadTickets::new(TicketBudget::default());
    let mut world_anchors = ChunkAnchors::new();
    for i in 0..9u64 {
        let p = BlockPos::new(coord((i as i32) * 160), 0, 0);
        world_anchors
            .place(DIM, p, i + 1, 0, true, &mut world_tickets)
            .unwrap();
    }
    assert_eq!(world_tickets.world_chunk_count(), 243);
    let err = world_anchors
        .place(
            DIM,
            BlockPos::new(9 * 160, 0, 0),
            10,
            0,
            true,
            &mut world_tickets,
        )
        .unwrap_err();
    assert!(err.to_string().contains("256"));
    assert_eq!(world_tickets.world_chunk_count(), 243);
}
