use mw_save::{
    decode_entries, encode_entries, load_all, save_all, DirStore, Persist, Reader, StateStore,
    WorldMeta, Writer,
};
use mw_world::{BlockPos, Registry};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn store(name: &str) -> (DirStore, PathBuf) {
    let dir = temp(name);
    let s = DirStore::create_legacy(
        &dir,
        &Registry::new(),
        WorldMeta {
            seed: 1,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    (s, dir)
}

/// 测试用：一个按位置存计数的“机器表”。
#[derive(Default, PartialEq, Debug)]
struct Counters(Vec<(BlockPos, u32)>);

impl Persist for Counters {
    fn domain(&self) -> &'static str {
        "counters"
    }
    fn save_state(&self) -> Vec<u8> {
        let entries: Vec<_> = self
            .0
            .iter()
            .map(|(p, n)| (*p, Writer::new().u32(*n).finish()))
            .collect();
        encode_entries(&entries)
    }
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut v = Vec::new();
        for (p, data) in decode_entries(bytes)? {
            v.push((p, Reader::new(&data).u32()?));
        }
        self.0 = v;
        Ok(())
    }
}

#[test]
fn writer_and_reader_roundtrip_and_reject_short_input() {
    let mut w = Writer::new();
    w.u8(7)
        .u32(9)
        .u64(1 << 40)
        .i32(-5)
        .str("机器")
        .pos(BlockPos::new(1, -2, 3));
    let bytes = w.finish();
    let mut r = Reader::new(&bytes);
    assert_eq!(r.u8().unwrap(), 7);
    assert_eq!(r.u32().unwrap(), 9);
    assert_eq!(r.u64().unwrap(), 1 << 40);
    assert_eq!(r.i32().unwrap(), -5);
    assert_eq!(r.str().unwrap(), "机器");
    assert_eq!(r.pos().unwrap(), BlockPos::new(1, -2, 3));
    assert!(r.is_empty());
    for cut in 0..bytes.len() {
        let mut r = Reader::new(&bytes[..cut]);
        let ok = r.u8().is_ok()
            && r.u32().is_ok()
            && r.u64().is_ok()
            && r.i32().is_ok()
            && r.str().is_ok()
            && r.pos().is_ok();
        assert!(!ok, "cut {cut} read fine");
    }
}

#[test]
fn entries_roundtrip_sorted_and_reject_trailing_bytes() {
    let e = vec![
        (BlockPos::new(5, 1, 1), vec![1, 2]),
        (BlockPos::new(-3, 9, 0), vec![]),
    ];
    let bytes = encode_entries(&e);
    let back = decode_entries(&bytes).unwrap();
    assert_eq!(back[0].0, BlockPos::new(-3, 9, 0));
    assert_eq!(back[1], (BlockPos::new(5, 1, 1), vec![1, 2]));
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode_entries(&extra).is_err());
}

#[test]
fn state_survives_reopen_and_missing_domain_is_none() {
    let (mut s, dir) = store("reopen");
    assert_eq!(s.read_state("machines").unwrap(), None);
    s.write_state("machines", b"hello").unwrap();
    drop(s);
    let mut s = DirStore::open(&dir, &Registry::new()).unwrap();
    assert_eq!(s.read_state("machines").unwrap().unwrap(), b"hello");
}

#[test]
fn bad_domain_names_are_refused() {
    let (mut s, _) = store("names");
    for d in ["", "A", "../x", "a b", "a.b"] {
        assert!(s.write_state(d, b"x").is_err(), "{d}");
        assert!(s.read_state(d).is_err(), "{d}");
    }
}

#[test]
fn corrupt_state_file_is_renamed_and_reported() {
    let (mut s, dir) = store("corrupt");
    s.write_state("tags", b"payload").unwrap();
    let path = dir.join("state.tags.mws");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[5] ^= 0xff;
    std::fs::write(&path, bytes).unwrap();
    assert!(s.read_state("tags").is_err());
    assert!(!path.exists());
    assert!(path.with_extension("corrupt").exists());
    assert_eq!(s.problems().len(), 1);
    assert_eq!(s.read_state("tags").unwrap(), None);
}

#[test]
fn read_state_checked_preserves_corrupt_file_without_renaming() {
    let (mut s, dir) = store("checked-corrupt");
    s.write_state("tags", b"payload").unwrap();
    let path = dir.join("state.tags.mws");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[5] ^= 0xff;
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        s.read_state_checked("tags"),
        Err(mw_save::SaveError::Corrupt(_))
    ));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(!path.with_extension("corrupt").exists());
    assert!(s.problems().is_empty());
}

#[test]
fn persist_roundtrip_through_the_store_and_bad_data_leaves_object_alone() {
    let (mut s, _) = store("persist");
    let a = Counters(vec![
        (BlockPos::new(1, 2, 3), 40),
        (BlockPos::new(0, 0, 0), 5),
    ]);
    assert!(save_all(&mut s, &[&a]).is_empty());
    let mut b = Counters::default();
    assert!(load_all(&mut s, &mut [&mut b]).is_empty());
    assert_eq!(b.0.len(), 2);
    assert!(b.0.contains(&(BlockPos::new(1, 2, 3), 40)));

    s.write_state("counters", &[1, 2, 3]).unwrap();
    let mut c = Counters(vec![(BlockPos::new(9, 9, 9), 1)]);
    let problems = load_all(&mut s, &mut [&mut c]);
    assert_eq!(problems.len(), 1);
    assert_eq!(c.0, vec![(BlockPos::new(9, 9, 9), 1)]);
}
