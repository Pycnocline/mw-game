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
    assert!(q.finish(b, Some(Duration::from_secs(1)), now));
    q.want(b, now);
    assert!(q.wanted.is_empty());
    q.want(b, now + Duration::from_secs(1));
    assert!(q.wanted.contains(&b));
    q.handle(Ask::Clear);
    q.want(b, now);
    assert!(q.next_new().is_empty(), "断线时不发请求");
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
