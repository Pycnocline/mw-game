use super::queue::{Queue, BATCH, NEAR_BATCH, RECENT};
use super::*;

fn online(at: ChunkPos, view: [u8; 2]) -> Queue {
    let mut q = Queue::default();
    q.handle(Ask::Spawn {
        at,
        view,
        serial: 1,
    });
    q
}

#[test]
fn nearest_chunk_goes_first_however_many_arrive_later() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    // 主线程由近到远地要，远处的几千个排在后面。
    for x in 0..=12 {
        for z in -12..=12 {
            for y in -6..=6 {
                q.want(ChunkPos::new(x, y, z), now);
            }
        }
    }
    let first = q.next_new();
    assert_eq!(first.len(), NEAR_BATCH);
    assert_eq!(first[0], ChunkPos::new(0, 0, 0));
    assert_eq!(first[1].x.abs() + first[1].y.abs() + first[1].z.abs(), 1);
    assert!(first
        .iter()
        .all(|p| p.x <= 3 && p.y.abs() <= 3 && p.z.abs() <= 3));
    // 身边取完之后，远处的一批带得多。
    let mut last = first;
    while last.len() == NEAR_BATCH {
        last = q.next_new();
    }
    assert_eq!(last.len(), BATCH);
}

#[test]
fn chunks_outside_the_server_window_are_not_asked_for() {
    let mut q = online(ChunkPos::new(0, 0, 0), [8, 4]);
    let now = Instant::now();
    for p in [
        ChunkPos::new(9, 0, 0),
        ChunkPos::new(0, 5, 0),
        ChunkPos::new(8, 4, -8),
    ] {
        q.want(p, now);
    }
    assert_eq!(q.next_new(), [ChunkPos::new(8, 4, -8)]);
    assert!(q.next_new().is_empty());
}

#[test]
fn in_flight_is_bounded_and_not_repeated() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    for x in -12..=12 {
        for z in -2..=2 {
            q.want(ChunkPos::new(x, 0, z), now);
        }
    }
    let sent = q.next_new();
    assert_eq!(sent.len(), NEAR_BATCH);
    q.want(sent[0], now);
    assert!(!q.wanted.contains(&sent[0]), "在途的不重复排");
    assert!(q.finish(sent[0], None, now));
    q.want(sent[0], now);
    assert!(!q.wanted.contains(&sent[0]), "刚交出去的先不重取");
    q.want(sent[0], now + RECENT);
    assert!(q.wanted.contains(&sent[0]));
}

#[test]
fn forgotten_and_failed_chunks_are_dropped_or_cooled() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    let (a, b) = (ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0));
    q.want(a, now);
    q.want(b, now);
    assert_eq!(q.next_new().len(), 2);
    q.handle(Ask::Forget(a));
    assert!(!q.finish(a, None, now), "卸载掉的区块结果不要");
    assert!(q.finish(b, Some((Duration::from_secs(1), CooldownKind::Busy)), now));
    q.want(b, now);
    assert!(q.wanted.is_empty());
    q.want(b, now + Duration::from_secs(1));
    assert!(q.wanted.contains(&b));
    q.handle(Ask::Clear);
    q.want(b, now);
    assert!(q.next_new().is_empty(), "断线时不发请求");
}

#[test]
fn failed_new_and_urgent_chunks_requeue_after_cooldown_but_refresh_does_not() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    let new_p = ChunkPos::new(1, 0, 0);
    let urgent_p = ChunkPos::new(2, 0, 0);
    let refresh_p = ChunkPos::new(3, 0, 0);
    q.want(new_p, now);
    assert_eq!(q.next_new(), [new_p]);
    assert!(q.finish(
        new_p,
        Some((Duration::from_millis(250), CooldownKind::Busy)),
        now
    ));
    q.expire(now + Duration::from_millis(100));
    assert!(!q.wanted.contains(&new_p));
    q.expire(now + Duration::from_millis(250));
    assert!(q.wanted.contains(&new_p), "新区块冷却到期应自动回流 wanted");
    assert_eq!(q.next_new(), [new_p]);

    q.handle(Ask::Urgent(urgent_p));
    assert_eq!(q.next_urgent(), [urgent_p]);
    assert!(q.finish(
        urgent_p,
        Some((Duration::from_millis(250), CooldownKind::Busy)),
        now
    ));
    q.expire(now + Duration::from_millis(250));
    assert_eq!(
        q.next_urgent(),
        [urgent_p],
        "紧急区块冷却到期应自动回流 urgent"
    );

    q.mark_refresh_flying(refresh_p);
    assert!(q.finish(
        refresh_p,
        Some((Duration::from_millis(250), CooldownKind::Busy)),
        now
    ));
    q.expire(now + Duration::from_millis(250));
    assert!(!q.wanted.contains(&refresh_p), "复查失败不得回流 wanted");
}

#[test]
fn forget_cancels_cooling_retry() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    let p = ChunkPos::new(1, 0, 0);
    q.want(p, now);
    assert_eq!(q.next_new(), [p]);
    assert!(q.finish(
        p,
        Some((Duration::from_millis(250), CooldownKind::Busy)),
        now
    ));
    q.handle(Ask::Forget(p));
    q.expire(now + Duration::from_secs(1));
    assert!(!q.wanted.contains(&p));
    assert!(!q.urgent.contains(&p));
}

#[test]
fn server_center_clears_rejected_cooldowns_and_unlocks_leading_edge() {
    let mut q = online(ChunkPos::new(0, 0, 0), [8, 4]);
    let now = Instant::now();
    // 客户端本地已走到 x=2，服务端尚未确认仍在 x=0。
    q.center = Some(ChunkPos::new(2, 0, 0));
    let lead = ChunkPos::new(9, 0, 0);
    q.want(lead, now);
    assert!(q.next_new().is_empty(), "超出服务端窗口的前缘区块暂不派发");
    assert!(q.wanted.contains(&lead), "前缘区块应保留在 wanted 中");

    // 边界块因服务端滞后被拒。
    let edge = ChunkPos::new(8, 0, 0);
    q.want(edge, now);
    assert_eq!(q.next_new(), [edge]);
    assert!(q.finish(
        edge,
        Some((Duration::from_secs(1), CooldownKind::Rejected)),
        now
    ));
    assert!(q.cooling.contains_key(&edge));

    q.handle(Ask::ServerCenter(ChunkPos::new(2, 0, 0)));
    assert!(!q.cooling.contains_key(&edge));
    let sent = q.next_new();
    assert!(
        sent.contains(&edge),
        "被拒冷却应在服务端确认新中心后立即回流"
    );
    assert!(
        sent.contains(&lead),
        "前缘区块应在服务端确认新中心后解锁派发"
    );
}

#[test]
fn an_edited_chunk_is_refetched_ahead_of_downloads_and_after_the_stale_one() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    let p = ChunkPos::new(1, 0, 0);
    q.want(p, now);
    assert_eq!(q.next_new(), [p]);
    q.handle(Ask::Forget(p));
    q.handle(Ask::Urgent(p));
    assert!(q.next_urgent().is_empty(), "旧的那份还在路上");
    assert!(!q.finish(p, None, now));
    assert_eq!(q.next_urgent(), [p]);
    assert!(q.finish(p, None, now));
}

#[test]
fn a_rejection_from_before_the_server_moved_is_retried_at_once() {
    let home = ChunkPos::new(0, 0, 0);
    let (late, fresh) = (ChunkPos::new(5, 0, 0), ChunkPos::new(6, 0, 0));
    let mut q = online(home, [12, 6]);
    q.server_center = None;
    let now = Instant::now();
    let refused = Some((Duration::from_secs(1), CooldownKind::Rejected));
    q.want(late, now);
    assert_eq!(q.next_new(), [late]);
    // 请求还在路上，服务端先确认了落点；随后才收到按旧位置给的拒绝。
    q.handle(Ask::ServerCenter(home));
    assert!(q.finish(late, refused, now));
    q.expire(now);
    assert_eq!(q.next_new(), [late], "不该白等一秒");
    // 落点确认之后的拒绝照常冷却，哪怕路上又走了一步：可能是服务端一直不给的区块。
    q.handle(Ask::ServerCenter(ChunkPos::new(1, 0, 0)));
    assert!(q.finish(late, refused, now));
    q.want(fresh, now);
    q.expire(now);
    assert_eq!(q.next_new(), [fresh]);
}
