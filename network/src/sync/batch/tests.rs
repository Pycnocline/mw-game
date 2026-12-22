use super::*;
use crate::sync::{Publication, Scene};
use mw_world::{BlockId, Chunk, LocalPos, NameTable, Registry};

fn registry(n: usize) -> Registry {
    let mut reg = Registry::new();
    for i in 1..n {
        let name = format!("base:some_rather_long_block_name_{i}");
        reg.register(mw_world::BlockDef::solid(&name, 1)).unwrap();
    }
    reg
}

fn publications(reg: &Registry, count: i32) -> Vec<Publication> {
    let names = Arc::new(NameTable::from_registry(reg));
    (0..count)
        .map(|x| {
            let mut chunk = Chunk::default();
            for i in 0..64 {
                chunk.set(LocalPos::from_index(i), BlockId(1 + x as u32 % 3));
            }
            let scene = Scene {
                pos: ChunkPos::new(x, 0, 0),
                revision: 1,
                chunk,
                entities: Default::default(),
                tones: Some([1; 128]),
            };
            Publication::new(scene, names.clone()).unwrap()
        })
        .collect()
}

fn parts(pubs: &[Publication], tag: [u8; 32]) -> Vec<Item> {
    pubs.iter().map(|p| Ok(p.part(tag))).collect()
}

fn wanted(count: i32) -> Vec<(ChunkPos, Option<&'static View>)> {
    (0..count).map(|x| (ChunkPos::new(x, 0, 0), None)).collect()
}

fn tables_of(reply: &Reply) -> Vec<Option<Arc<Tables>>> {
    let parse = |(d, r): &([u8; 32], Option<_>)| {
        let r = r.as_ref()?;
        Some(Arc::new(Tables::parse(*d, reply.bytes(r)).unwrap()))
    };
    reply.heads.iter().map(parse).collect()
}

#[test]
fn name_tables_travel_once_and_never_again() {
    // 真实方块表有两千多个名字，超过压缩窗口；以前每块带一份，一批就是几百 KB。
    let reg = registry(2400);
    let pubs = publications(&reg, 32);
    let first = encode_reply(&parts(&pubs, [0; 32]), &[], false);
    let reply = Reply::open(&first, 32).unwrap();
    assert_eq!(reply.heads.len(), 1);
    let tables = tables_of(&reply);
    let known = [reply.heads[0].0];

    let later = encode_reply(&parts(&pubs, [0; 32]), &known, false);
    assert!(later.len() < 2000, "表已有，只剩正文：{}", later.len());
    let deferred = encode_reply(&parts(&pubs, [0; 32]), &[], true);
    assert_eq!(later, deferred, "别的批在取，这一批也不带");
    assert!(first.len() < 40_000, "头一批只带一份：{}", first.len());

    let again = Reply::open(&later, 32).unwrap();
    assert!(again.heads[0].1.is_none());
    for (x, got) in again
        .decode(&wanted(32), &tables, &reg)
        .into_iter()
        .enumerate()
    {
        let (how, view) = got.unwrap();
        assert_eq!(how, Transfer::Full);
        // 与单块请求解出来的完全一样，标签也一样，差量才接得上。
        let whole = pubs[x].reply_for_test([0; 32]);
        let pos = ChunkPos::new(x as i32, 0, 0);
        let (_, single) = crate::sync::decode::decode(&whole[4..], pos, None, &reg, None).unwrap();
        assert_eq!(view, single);
    }
}

#[test]
fn unchanged_and_changed_chunks_follow_the_base_from_a_batch() {
    let reg = registry(5);
    let mut pubs = publications(&reg, 2);
    let reply = Reply::open(&encode_reply(&parts(&pubs, [0; 32]), &[], false), 2).unwrap();
    let views: Vec<View> = reply
        .decode(&wanted(2), &tables_of(&reply), &reg)
        .into_iter()
        .map(|r| r.unwrap().1)
        .collect();
    let mut next = views[1].scene().clone();
    next.revision = 2;
    next.chunk.set(LocalPos::from_index(4000), BlockId(2));
    pubs[1].advance(next.clone()).unwrap();

    let items: Vec<Item> = pubs
        .iter()
        .zip(&views)
        .map(|(p, v)| Ok(p.part(v.tag())))
        .collect();
    let reply = Reply::open(&encode_reply(&items, &[], false), 2).unwrap();
    assert!(reply.heads.is_empty());
    let asked = [
        (views[0].scene().pos, Some(&views[0])),
        (views[1].scene().pos, Some(&views[1])),
    ];
    let got = reply.decode(&asked, &[], &reg);
    let (how, same) = got[0].as_ref().unwrap();
    assert_eq!((*how, same), (Transfer::Unchanged, &views[0]));
    let (how, moved) = got[1].as_ref().unwrap();
    assert_eq!((*how, moved.scene()), (Transfer::Delta, &next));
}

#[test]
fn a_missing_table_only_delays_its_chunks() {
    let reg = registry(5);
    let pubs = publications(&reg, 2);
    let mut items = parts(&pubs, [0; 32]);
    items[1] = Err(RequestError::Rejected);
    let reply = Reply::open(&encode_reply(&items, &[], true), 2).unwrap();
    let got = reply.decode(&wanted(2), &[None], &reg);
    let code = |i: usize| RequestError::of(got[i].as_ref().unwrap_err());
    assert_eq!(code(0), Some(RequestError::Busy));
    assert_eq!(code(1), Some(RequestError::Rejected));
}

#[test]
fn damaged_replies_are_rejected() {
    let reg = registry(5);
    let bytes = encode_reply(&parts(&publications(&reg, 3), [0; 32]), &[], false);
    assert!(Reply::open(&bytes, 3).is_ok());
    assert!(Reply::open(&bytes, 2).is_err());
    assert!(Reply::open(&bytes, 4).is_err());
    assert!(Reply::open(&bytes[..bytes.len() - 3], 3).is_err());
}

#[tokio::test]
async fn requests_round_trip() {
    let ask = Ask {
        known: vec![[3; 32], [4; 32]],
        defer: false,
        wanted: vec![
            (ChunkPos::new(-1, 2, i32::MAX), None),
            (ChunkPos::new(0, 0, 0), Some([9; 32])),
        ],
    };
    let scope = DimScope::main();
    let bytes = ask.encode(&[7; 32], &scope);
    let at = 4 + 32 + scope.encode().len();
    let back = Ask::read(&mut &bytes[at..]).await.unwrap();
    assert_eq!((back.known, back.defer), (ask.known, ask.defer));
    assert_eq!(back.wanted, ask.wanted);
    assert!(Ask::read(&mut &bytes[at..bytes.len() - 1]).await.is_err());
    let longer = [&bytes[at..], &[0]].concat();
    assert!(Ask::read(&mut longer.as_slice()).await.is_err());
}
