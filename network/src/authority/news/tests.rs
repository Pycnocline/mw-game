use super::*;

#[test]
fn seen_and_news_round_trip_and_reject_bad_bytes() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    for inventory in [None, Some((9, false)), Some((9, true))] {
        let seen = Seen {
            inventory,
            death: 2,
            status: fingerprint("20 0"),
            chat: 4,
            scenes: 5,
        };
        let raw = seen.encode();
        let back = rt.block_on(Seen::read_from(&mut raw.as_slice())).unwrap();
        assert_eq!(back, seen);
    }
    let news = News {
        inventory: true,
        life: false,
        chat: true,
        scenes: 77,
        chunks: vec![(ChunkPos::new(-3, 4, 1_000_000), 12)],
    };
    let raw = news.encode();
    assert_eq!(News::decode(&raw).unwrap(), news);
    assert!(News::decode(&raw[..raw.len() - 1]).is_err());
    assert!(News::decode(&[8, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
}

#[test]
fn old_chunk_changes_are_dropped_from_the_front() {
    let mut host = NewsHost::default();
    let dim = DimensionId::main();
    assert_eq!(host.cursor(), 1);
    host.note(&dim, 3, (0..LOG as i32 + 5).map(|x| ChunkPos::new(x, 0, 0)));
    assert_eq!(host.log.len(), LOG);
    assert_eq!(host.log[0].1.pos, ChunkPos::new(5, 0, 0));
    assert_eq!(host.cursor(), LOG as u64 + 6);
}
