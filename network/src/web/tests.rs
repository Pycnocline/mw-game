use super::*;
use mw_world::{BlockDef, BlockId, LocalPos};

fn world() -> (BTreeMap<ChunkPos, Chunk>, Vec<String>) {
    let mut c = Chunk::default();
    c.set(LocalPos::new(1, 0, 1), BlockId(1));
    (
        BTreeMap::from([(ChunkPos::new(0, 0, 0), c)]),
        vec!["base:air".into(), "base:stone".into()],
    )
}

#[test]
fn feed_publishes_columns_and_explores_around_players() {
    let dir = tempfile::tempdir().unwrap();
    let setup = WebSetup::new("127.0.0.1:0".parse().unwrap(), false, dir.path()).unwrap();
    let shared = Shared::open(&setup).unwrap();
    let (chunks, names) = world();
    let mut feed = Feed::new(shared.clone(), &names, None);
    feed.tick(&chunks, &[(PlayerId(3), [8.0, 1.0, 8.0])]);
    assert!(shared.map().columns.column(1, 1).is_some());
    assert!(shared.map().fog.team(3).is_explored(0, 0));
    assert!(shared.map().fog.team(3).is_explored(-4, 4));
    assert!(!shared.map().fog.team(3).is_explored(5, 0));
    assert!(!shared.map().fog.team(4).is_explored(0, 0));
    drop(feed);
    drop(shared);
    assert!(dir.path().join("web/fog.bin").exists());
    assert!(dir.path().join("web/columns.bin").exists());
    let _ = BlockDef::solid("x", 0);
}
