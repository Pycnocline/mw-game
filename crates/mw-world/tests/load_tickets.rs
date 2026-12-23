//! 加载票规则测试：出生区配置、重叠去重预算、到期回收、原子拒绝与存读档编解码。

use mw_coord::coord;
use mw_world::{
    ChunkPos, LoadTickets, TicketBudget, TicketError, TicketSource, DEFAULT_PLAYER_TICKET_LIMIT,
    DEFAULT_SPAWN_LOAD_RADIUS, DEFAULT_WORLD_TICKET_LIMIT,
};

#[test]
fn spawn_ticket_defaults_and_zero_disables() {
    let mut t = LoadTickets::default();
    let center = ChunkPos::new(2, 0, -3);
    let id = t
        .set_spawn(center, DEFAULT_SPAWN_LOAD_RADIUS, 1)
        .unwrap()
        .unwrap();
    assert_eq!(t.world_chunk_count(), 27);
    assert!(t.is_forced(center));
    assert!(t.is_forced(ChunkPos::new(3, 1, -2)));
    assert!(!t.is_forced(ChunkPos::new(4, 0, -3)));
    assert_eq!(t.list()[0].id, id);

    // 水平半径 0 关闭出生区强制加载。
    assert_eq!(t.set_spawn(center, 0, 1).unwrap(), None);
    assert_eq!(t.world_chunk_count(), 0);
    assert!(t.list().is_empty());
}

#[test]
fn budget_dedups_overlaps_and_rejects_atomically() {
    let mut t = LoadTickets::default();
    assert_eq!(t.budget().world_limit, DEFAULT_WORLD_TICKET_LIMIT);
    assert_eq!(t.budget().player_limit, DEFAULT_PLAYER_TICKET_LIMIT);

    // 单玩家 r_h=1, r_v=1 占 27 块。
    let a = t
        .add(
            TicketSource::Command,
            7,
            ChunkPos::new(0, 0, 0),
            1,
            1,
            None,
            0,
        )
        .unwrap();
    // 与第一张完全重叠，去重后仍为 27 块。
    let b = t
        .add(
            TicketSource::Command,
            7,
            ChunkPos::new(0, 0, 0),
            1,
            1,
            None,
            0,
        )
        .unwrap();
    assert_ne!(a.id, b.id);
    assert_eq!(t.player_chunk_count(7), 27);
    assert_eq!(t.world_chunk_count(), 27);

    // 同一玩家再加不重叠 2x2x3 -> 27 + 75 > 64，整次拒绝且原状态不变。
    let before = t.clone();
    let err = t
        .add(
            TicketSource::Command,
            7,
            ChunkPos::new(20, 0, 0),
            2,
            1,
            None,
            0,
        )
        .unwrap_err();
    assert!(matches!(err, TicketError::PlayerLimitExceeded { .. }));
    assert_eq!(t, before);

    // 世界预算测试：多个玩家累计超过 256 时整次拒绝。
    let mut w = LoadTickets::new(TicketBudget {
        world_limit: 256,
        player_limit: 64,
    });
    for i in 0..9 {
        w.add(
            TicketSource::Command,
            i + 1,
            ChunkPos::new(coord((i as i32) * 20), 0, 0),
            1,
            1,
            None,
            0,
        )
        .unwrap();
    }
    assert_eq!(w.world_chunk_count(), 243);
    let snap = w.clone();
    let err = w
        .add(
            TicketSource::Command,
            99,
            ChunkPos::new(500, 0, 0),
            1,
            1,
            None,
            0,
        )
        .unwrap_err();
    assert_eq!(
        err,
        TicketError::WorldLimitExceeded {
            next: 270,
            limit: 256
        }
    );
    assert_eq!(w, snap);
}

#[test]
fn temporary_ticket_expires_only_on_game_time_and_round_trips_codec() {
    let mut t = LoadTickets::default();
    let pos = ChunkPos::new(5, 2, -4);
    let temp = t
        .add(TicketSource::Internal, 3, pos, 0, 1, Some(10_000), 1_000)
        .unwrap();
    let perm = t
        .add(
            TicketSource::Command,
            3,
            ChunkPos::new(10, 0, 0),
            0,
            0,
            None,
            1_000,
        )
        .unwrap();

    // 未到到期时刻不会过期。
    assert!(t.expire(9_999).is_empty());
    assert!(t.is_forced(pos));

    // 存读档往返保留临时票与到期时刻、编号计数器。
    let bytes = t.encode();
    let mut restored = LoadTickets::decode(&bytes).unwrap();
    assert_eq!(restored.list(), t.list());
    assert_eq!(restored.forced_chunks(), t.forced_chunks());
    let after_next = restored
        .add(
            TicketSource::Command,
            3,
            ChunkPos::new(20, 0, 0),
            0,
            0,
            None,
            9_999,
        )
        .unwrap();
    assert!(after_next.id > perm.id && after_next.id > temp.id);

    // 到达游戏时刻 10_000 后自动清理。
    let gone = restored.expire(10_000);
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].id, temp.id);
    assert!(!restored.is_forced(pos));
    assert!(restored.is_forced(perm.center));

    // 续期可将临时票改为永久票或延后到期。
    let renewed = restored.renew(after_next.id, Some(25_000)).unwrap();
    assert_eq!(renewed.expires_at_ms, Some(25_000));
    assert!(restored.expire(24_999).is_empty());
    assert_eq!(restored.expire(25_000).len(), 1);

    // 损坏版本和多余尾字节均被拒绝。
    let mut bad_ver = bytes.clone();
    bad_ver[4] = 99;
    assert!(matches!(
        LoadTickets::decode(&bad_ver),
        Err(TicketError::Corrupt(_))
    ));
    let mut trailing = bytes;
    trailing.push(0);
    assert!(matches!(
        LoadTickets::decode(&trailing),
        Err(TicketError::Corrupt(_))
    ));
}

#[test]
fn ticket_expiry_is_identical_across_20hz_and_60hz_game_time_steps() {
    let run = |steps_ms: &[u64]| {
        let mut t = LoadTickets::default();
        let p1 = ChunkPos::new(10, 0, 10);
        let p2 = ChunkPos::new(-10, 0, -10);
        t.add(TicketSource::Internal, 1, p1, 0, 1, Some(3_000), 0)
            .unwrap();
        t.add(TicketSource::Internal, 1, p2, 1, 0, Some(6_000), 0)
            .unwrap();
        let mut now = 0u64;
        for &dt in steps_ms {
            now += dt;
            let _ = t.expire(now);
        }
        (now, t.list(), t.forced_chunks().clone())
    };
    // 恰好推进到 6_000ms：20 Hz（50ms 步长）与 60 Hz（16/17ms 交替近似）结果一致。
    let steps_20hz = vec![50u64; 120];
    let mut steps_60hz = Vec::new();
    let mut acc = 0u64;
    let mut idx = 0u64;
    while acc < 6_000 {
        let dt = if idx % 3 == 0 { 16 } else { 17 };
        let step = dt.min(6_000 - acc);
        steps_60hz.push(step);
        acc += step;
        idx += 1;
    }
    assert_eq!(run(&steps_20hz[..60]), {
        let mut s = Vec::new();
        let mut a = 0u64;
        let mut i = 0u64;
        while a < 3_000 {
            let step = (if i % 3 == 0 { 16 } else { 17 }).min(3_000 - a);
            s.push(step);
            a += step;
            i += 1;
        }
        run(&s)
    });
    assert_eq!(run(&steps_20hz), run(&steps_60hz));
}
