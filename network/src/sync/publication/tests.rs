use super::*;
use aws_lc_rs::digest::{digest, SHA256};
use mw_wire::{open, Kind};
use mw_world::{BlockId, ChunkPos, LocalPos};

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
        tones: None,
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

#[test]
fn publication_clones_share_the_exact_wire_variant_and_release_old_replies() {
    let blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut scene = Scene {
        pos: ChunkPos::new(7, 0, -3),
        revision: 1,
        chunk: Chunk::default(),
        entities: BTreeMap::new(),
        tones: None,
    };
    let mut current = Publication::new(scene.clone(), blocks).unwrap();
    let base = current.tag;
    let original = current.reply([0; 32]);
    let old = Arc::downgrade(&original);
    scene.revision += 1;
    scene.chunk.set(LocalPos::from_index(0), BlockId(1));
    current.advance(scene).unwrap();
    // 旧版的最后一次发送结束后，发布端不会保留它。
    assert_eq!(Arc::strong_count(&original), 1);
    drop(original);
    assert!(old.upgrade().is_none());

    let other = current.clone();
    let tag = current.tag;
    for requested in [[0; 32], base, tag] {
        let bytes = current.reply(requested);
        assert!(Arc::ptr_eq(&bytes, &other.reply(requested)));
        assert_eq!(
            u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize,
            bytes.len() - 4
        );
        assert_eq!(&bytes[4..36], &tag);
    }
    let full = current.reply([0; 32]);
    assert_eq!(digest(&SHA256, &full[36..]).as_ref(), &tag);
    assert_eq!(current.reply(tag).len(), 36);
    assert_eq!(
        frame_kinds(&current.reply(base)),
        vec![Kind::ChunkDelta, Kind::Entity]
    );
    assert!(Arc::ptr_eq(&full, &current.reply([1; 32])));
}

#[test]
fn water_tones_travel_with_the_full_scene_only() {
    let pos = ChunkPos::new(0, 0, 0);
    let blocks = Arc::new(NameTable::from_names(vec!["base:air".into()]));
    let mut scene = Scene {
        pos,
        revision: 1,
        chunk: Chunk::default(),
        entities: BTreeMap::new(),
        tones: Some([0b0110_0001; 128]),
    };
    let mut pub_ = Publication::new(scene.clone(), blocks).unwrap();
    let registry = mw_world::Registry::new();
    let decode = |reply: &[u8], base| {
        crate::sync::decode::decode(&reply[4..], pos, base, &registry, None).unwrap()
    };
    let (_, full) = decode(&pub_.reply([0; 32]), None);
    assert_eq!(full.scene().tones, scene.tones);
    let tag = pub_.tag;
    scene.revision = 2;
    pub_.advance(scene.clone()).unwrap();
    let delta = pub_.reply(tag);
    assert!(!frame_kinds(&delta).contains(&Kind::WaterTones));
    let (_, next) = decode(&delta, Some(&full));
    assert_eq!(next.scene().tones, scene.tones);
}
