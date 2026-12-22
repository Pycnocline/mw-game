use super::queue::{Queue, PARALLEL, RECENT};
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
    assert_eq!(q.next().map(|(p, _)| p), Some(ChunkPos::new(0, 0, 0)));
    let second = q.next().map(|(p, _)| p).unwrap();
    assert_eq!(second.x.abs() + second.y.abs() + second.z.abs(), 1);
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
    assert_eq!(q.next().map(|(p, _)| p), Some(ChunkPos::new(8, 4, -8)));
    assert!(q.next().is_none());
}

#[test]
fn in_flight_is_bounded_and_not_repeated() {
    let mut q = online(ChunkPos::new(0, 0, 0), [12, 6]);
    let now = Instant::now();
    for x in -12..=12 {
        q.want(ChunkPos::new(x, 0, 0), now);
    }
    let sent: Vec<_> = std::iter::from_fn(|| q.next()).map(|(p, _)| p).collect();
    assert_eq!(sent.len(), PARALLEL);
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
    while q.next().is_some() {}
    q.handle(Ask::Forget(a));
    assert!(!q.finish(a, None, now), "卸载掉的区块结果不要");
    assert!(q.finish(b, Some(Duration::from_secs(1)), now));
    q.want(b, now);
    assert!(q.wanted.is_empty());
    q.want(b, now + Duration::from_secs(1));
    assert!(q.wanted.contains(&b));
    q.handle(Ask::Clear);
    q.want(b, now);
    assert!(q.next().is_none(), "断线时不发请求");
}
