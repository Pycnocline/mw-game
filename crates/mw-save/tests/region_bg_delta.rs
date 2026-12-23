//! 后台写盘模式下的区域增量补丁、自动压紧、巡检与跨代读取一致性测试（#1210）。

use mw_coord::coord;
use mw_save::inspect::inspect;
use mw_save::region_v2::COMPACT_APPENDS;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-save-1210-bg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn reg() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:dirt", 2)).unwrap();
    r
}

fn make_chunk(seed: usize) -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    for k in 0..32 {
        c.set(
            LocalPos::from_index((seed * 37 + k * 89) % 4096),
            BlockId(2),
        );
    }
    c
}

#[test]
fn background_mode_writes_deltas_compacts_and_matches_on_reopen() {
    let d = temp_dir("delta");
    let r = reg();
    let mut s = DirStore::create(&d, &r, WorldMeta::default()).unwrap();
    s.enable_background().unwrap();
    for i in 0..512usize {
        s.put(
            ChunkPos::new(
                coord((i % 8) as i32),
                coord(((i / 8) % 8) as i32),
                coord((i / 64) as i32),
            ),
            &make_chunk(i),
        );
    }
    s.flush().unwrap();
    s.barrier().unwrap();
    let base_bytes = inspect(&d).unwrap().parts["地形"].bytes;

    let mut saw_delta = false;
    let mut saw_compact = false;
    let target = ChunkPos::new(0, 0, 0);
    for round in 0..(COMPACT_APPENDS + 2) {
        let mut c = make_chunk(0);
        c.set(
            LocalPos::from_index(round as usize),
            BlockId(if round % 2 == 0 { 1 } else { 2 }),
        );
        s.put(target, &c);
        s.flush().unwrap();
        s.barrier().unwrap();
        // 在途/落盘后读取立即反映最新修改。
        let got = s.get(target).unwrap().unwrap();
        assert_eq!(
            got.get(LocalPos::from_index(round as usize)),
            BlockId(if round % 2 == 0 { 1 } else { 2 })
        );
        let written = inspect(&d).unwrap().parts["地形"].written;
        if written * 20 < base_bytes {
            saw_delta = true;
        }
        if saw_delta && written >= base_bytes / 2 {
            saw_compact = true;
        }
    }
    assert!(saw_delta, "后台模式也应产生轻量增量补丁");
    assert!(saw_compact, "后台模式达到阈值后应自动压紧");
    drop(s);

    // 重新打开 + 开档巡检校验通过（覆盖基础文件与所有补丁文件）。
    let mut reopened = DirStore::open_writable(&d, &r).unwrap();
    let last_round = COMPACT_APPENDS + 1;
    assert_eq!(
        reopened
            .get(target)
            .unwrap()
            .unwrap()
            .get(LocalPos::from_index(last_round as usize)),
        BlockId(if last_round % 2 == 0 { 1 } else { 2 })
    );
    assert_eq!(
        reopened.get(ChunkPos::new(7, 7, 7)).unwrap().unwrap(),
        make_chunk(511)
    );
    drop(reopened);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn corrupted_delta_file_in_generation_falls_back_to_previous_or_errors() {
    let d = temp_dir("corrupt-delta");
    let r = reg();
    let mut s = DirStore::create(&d, &r, WorldMeta::default()).unwrap();
    for i in 0..64usize {
        s.put(
            ChunkPos::new(coord((i % 8) as i32), coord((i / 8) as i32), 0),
            &make_chunk(i),
        );
    }
    s.flush().unwrap(); // base gen
    let mut edited = make_chunk(0);
    edited.set(LocalPos::from_index(5), BlockId(2));
    s.put(ChunkPos::new(0, 0, 0), &edited);
    s.flush().unwrap(); // delta gen
    drop(s);

    // 找出 .mwd 补丁文件并翻转中间字节（保持长度不变）。
    let delta_name = std::fs::read_dir(&d)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.ends_with(".mwd"))
        .expect("应存在 .mwd 增量补丁文件");
    let delta_path = d.join(&delta_name);
    let mut bytes = std::fs::read(&delta_path).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xff;
    std::fs::write(&delta_path, &bytes).unwrap();

    // read_checked 必须报告损坏而不是静默返回旧值或空值。
    let ro = DirStore::open_readonly(&d, &r).unwrap();
    assert!(ro.read_checked(ChunkPos::new(0, 0, 0)).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn crash_at_every_step_of_delta_append_and_compaction() {
    use mw_save::generation::{FaultIo, GenStore, Tear};
    use mw_save::region_v2::encode_delta;
    use mw_save::{encode_chunk, encode_region_v2};
    use std::collections::BTreeMap;

    let enc = |c: &Chunk| encode_chunk(c, &|id| id);
    let mut base_store = GenStore::open(FaultIo::new()).unwrap();
    let mut full = BTreeMap::new();
    for i in 0..8i32 {
        full.insert(ChunkPos::new(coord(i), 0, 0), enc(&make_chunk(i as usize)));
    }
    let mut tx = base_store.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.put_region([0, 0, 0], encode_region_v2(&full));
    tx.commit(1).unwrap();
    let old_entries = base_store.read_region_entries([0, 0, 0]).unwrap().unwrap();
    let snap = base_store.into_io();

    let mut patch = BTreeMap::new();
    patch.insert(ChunkPos::new(0, 0, 0), enc(&make_chunk(77)));
    let delta_bytes = encode_delta(&patch);

    // 增量提交逐点崩溃：只读到旧代或新代。
    let mut probe = GenStore::open(snap.clone()).unwrap();
    let mut tx = probe.begin_commit();
    tx.put_region_delta([0, 0, 0], delta_bytes.clone());
    tx.commit(2).unwrap();
    let new_entries = probe.read_region_entries([0, 0, 0]).unwrap().unwrap();
    let delta_snap = probe.into_io();
    let total = delta_snap.ops() - snap.ops();
    for k in 0..=total {
        let mut io = snap.clone();
        io.crash_at(io.ops() + k);
        let mut st = GenStore::open(io).unwrap();
        let mut tx = st.begin_commit();
        tx.put_region_delta([0, 0, 0], delta_bytes.clone());
        let _ = tx.commit(2);
        let back = GenStore::open(st.into_io().restart(Tear::Half)).unwrap();
        let got = back.read_region_entries([0, 0, 0]).unwrap().unwrap();
        assert!(got == old_entries || got == new_entries, "delta k={k}");
    }

    // 压紧提交逐点崩溃：只读到压紧前（含补丁）或压紧后（无补丁且数据相同）。
    let mut compact_full = new_entries.clone();
    compact_full.insert(ChunkPos::new(1, 0, 0), enc(&make_chunk(88)));
    let compacted = encode_region_v2(&compact_full);
    let mut cprobe = GenStore::open(delta_snap.clone()).unwrap();
    let mut tx = cprobe.begin_commit();
    tx.put_region([0, 0, 0], compacted.clone());
    tx.commit(3).unwrap();
    let ctotal = cprobe.into_io().ops() - delta_snap.ops();
    for k in 0..=ctotal {
        let mut io = delta_snap.clone();
        io.crash_at(io.ops() + k);
        let mut st = GenStore::open(io).unwrap();
        let mut tx = st.begin_commit();
        tx.put_region([0, 0, 0], compacted.clone());
        let _ = tx.commit(3);
        let back = GenStore::open(st.into_io().restart(Tear::Half)).unwrap();
        let got = back.read_region_entries([0, 0, 0]).unwrap().unwrap();
        assert!(got == new_entries || got == compact_full, "compact k={k}");
    }
}

#[test]
fn manifest_v4_validates_deltas_and_dual_reads_legacy_v2() {
    use mw_save::fnv1a_32;
    use mw_save::generation::{is_managed, FaultIo, GenStore, Manifest, SaveIo};

    assert!(is_managed("r.0.0.0.3.mwd"));
    assert!(is_managed("r.base-nether.-1.0.2.5.mwd"));
    assert!(!is_managed("r.0.0.0.mwd"));

    let meta = b"seed 1\n";
    let r1 = b"region1!";
    let body = format!(
        "mw-save-manifest 2\ngen 1\nprev none\ntime_ms 0\n\
         meta world.1.txt {} {:08x}\n\
         region 0 0 0 r.0.0.0.1.mwr {} {:08x}\n",
        meta.len(),
        fnv1a_32(meta),
        r1.len(),
        fnv1a_32(r1),
    );
    let legacy = format!("{body}checksum {:08x}\n", fnv1a_32(body.as_bytes()));
    let mut io = FaultIo::new();
    io.write_file("world.1.txt", meta).unwrap();
    io.write_file("r.0.0.0.1.mwr", r1).unwrap();
    io.write_file("save.1.manifest", legacy.as_bytes()).unwrap();
    let mut s = GenStore::open(io).unwrap();
    let mut tx = s.begin_commit();
    tx.put_region_delta([0, 0, 0], vec![7; 12]);
    assert_eq!(tx.commit(10).unwrap(), 2);
    let m = s.manifest().unwrap().clone();
    assert_eq!(m.region_deltas[&[0, 0, 0]].len(), 1);
    let text = m.to_text();
    assert!(text.starts_with("mw-save-manifest 4\n"));
    assert_eq!(Manifest::from_text(&text).unwrap(), m);

    let mut flipped = text.into_bytes();
    let end = flipped.len() - 2;
    flipped[end] = if flipped[end] == b'0' { b'1' } else { b'0' };
    assert!(Manifest::from_text(std::str::from_utf8(&flipped).unwrap()).is_err());

    let mut orphan = m.clone();
    orphan.regions.clear();
    assert!(Manifest::from_text(&orphan.to_text()).is_err());
}

#[test]
fn dirstore_sync_delta_write_amplification_and_compaction() {
    let d = temp_dir("sync-delta");
    let r = reg();
    let mut s = DirStore::create(&d, &r, WorldMeta::default()).unwrap();
    for i in 0..512usize {
        s.put(
            ChunkPos::new(
                coord((i % 8) as i32),
                coord(((i / 8) % 8) as i32),
                coord((i / 64) as i32),
            ),
            &make_chunk(i),
        );
    }
    s.flush().unwrap();
    let base_bytes = inspect(&d).unwrap().parts["地形"].bytes;
    let (mut saw_delta, mut saw_compact) = (false, false);
    for round in 0..(COMPACT_APPENDS + 2) {
        let mut c = make_chunk(0);
        c.set(
            LocalPos::from_index(round as usize),
            BlockId(if round % 2 == 0 { 1 } else { 2 }),
        );
        s.put(ChunkPos::new(0, 0, 0), &c);
        s.flush().unwrap();
        let written = inspect(&d).unwrap().parts["地形"].written;
        if written * 20 < base_bytes {
            saw_delta = true;
        }
        if saw_delta && written >= base_bytes / 2 {
            saw_compact = true;
        }
    }
    assert!(saw_delta && saw_compact);
    drop(s);
    let mut reopened = DirStore::open(&d, &r).unwrap();
    let c0 = reopened.get(ChunkPos::new(0, 0, 0)).unwrap().unwrap();
    let last = COMPACT_APPENDS + 1;
    assert_eq!(
        c0.get(LocalPos::from_index(last as usize)),
        BlockId(if last % 2 == 0 { 1 } else { 2 })
    );
    assert_eq!(
        reopened.get(ChunkPos::new(7, 7, 7)).unwrap().unwrap(),
        make_chunk(511)
    );
    let _ = std::fs::remove_dir_all(&d);
}
