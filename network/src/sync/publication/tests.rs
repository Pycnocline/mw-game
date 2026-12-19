use super::*;
use mw_wire::open;
use mw_world::{ChunkPos, LocalPos};

fn frame_kinds(reply: &[u8]) -> Vec<Kind> {
    let mut rest = &reply[4 + 32..];
    let mut kinds = Vec::new();
    while !rest.is_empty() {
        let len = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        let frame = &rest[4..4 + len];
        rest = &rest[4 + len..];
        kinds.push(open(frame).unwrap().1);
    }
    kinds
}

#[test]
fn delta_omits_unchanged_tables_and_appends_suffix_only() {
    let pos = ChunkPos::new(0, 0, 0);
    let blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let items = Arc::new(NameTable::from_names(vec!["base:iron".into()]));
    let mut s1 = Scene {
        pos,
        revision: 1,
        chunk: Chunk::default(),
        entities: BTreeMap::new(),
    };
    let mut pub_ = Publication::new_with_items(s1.clone(), blocks.clone(), items.clone()).unwrap();
    let full_reply = pub_.reply([0; 32]);
    assert_eq!(
        frame_kinds(&full_reply),
        vec![Kind::Table, Kind::ItemTable, Kind::ChunkFull, Kind::Entity]
    );
    let tag1 = pub_.tag;

    s1.revision = 2;
    s1.chunk.set(LocalPos::from_index(0), BlockId(1));
    pub_.advance_with_tables(s1.clone(), blocks.clone(), items.clone())
        .unwrap();
    assert_eq!(
        frame_kinds(&pub_.reply(tag1)),
        vec![Kind::ChunkDelta, Kind::Entity]
    );
    let tag2 = pub_.tag;

    let blocks2 = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:sand".into(),
    ]));
    s1.revision = 3;
    s1.chunk.set(LocalPos::from_index(1), BlockId(2));
    pub_.advance_with_tables(s1, blocks2, items).unwrap();
    assert_eq!(
        frame_kinds(&pub_.reply(tag2)),
        vec![Kind::Table, Kind::ChunkDelta, Kind::Entity]
    );
}
