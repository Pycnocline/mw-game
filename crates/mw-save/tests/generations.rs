//! 代文件存档：读档只认完整的一代，崩溃在任何一步都不会混读。

use mw_save::generation::{is_managed, FaultIo, GenStore, SaveIo, Tear};

type Digest = Vec<(String, Vec<u8>)>;

/// 一代的“世界摘要”：元数据、全部域和区域的内容。
fn digest(s: &GenStore<FaultIo>) -> Digest {
    let mut out = vec![(
        "meta".to_string(),
        s.read_meta().unwrap().unwrap_or_default(),
    )];
    if let Some(m) = s.manifest() {
        for d in m.domains.keys() {
            out.push((format!("d:{d}"), s.read_domain(d).unwrap().unwrap()));
        }
        for r in m.regions.keys() {
            out.push((format!("r:{r:?}"), s.read_region(*r).unwrap().unwrap()));
        }
    }
    out
}

/// 第 n 代的内容：n 越大改动越多，部分域和区域保持不变。
fn commit_gen(s: &mut GenStore<FaultIo>, n: u8) -> Result<u64, mw_save::SaveError> {
    let mut tx = s.begin_commit();
    tx.set_meta(format!("seed 1\nplayer {n}\n").into_bytes());
    tx.put_domain("chests", vec![n; 40]);
    if n % 2 == 0 {
        tx.put_domain("machines", vec![n; 64]);
    }
    tx.put_region([0, 0, 0], vec![n; 100]);
    if n >= 2 {
        tx.put_region([-1, 0, 3], vec![n; 80]);
    }
    tx.commit(u64::from(n) * 1000)
}

fn fresh() -> GenStore<FaultIo> {
    GenStore::open(FaultIo::new()).unwrap()
}

#[test]
fn commits_roundtrip_and_inherit_untouched_files() {
    let mut s = fresh();
    assert_eq!(s.generation(), 0);
    commit_gen(&mut s, 1).unwrap();
    commit_gen(&mut s, 2).unwrap();
    let s = GenStore::open(s.into_io()).unwrap();
    assert_eq!(s.generation(), 2);
    assert_eq!(s.read_domain("chests").unwrap().unwrap(), vec![2; 40]);
    assert_eq!(s.read_region([-1, 0, 3]).unwrap().unwrap(), vec![2; 80]);
    assert!(s.read_domain("nope").unwrap().is_none());
}

#[test]
fn unchanged_content_writes_no_new_generation_and_no_new_file() {
    let mut s = fresh();
    commit_gen(&mut s, 1).unwrap();
    let before = s.manifest().unwrap().clone();
    let mut tx = s.begin_commit();
    tx.put_domain("chests", vec![1; 40])
        .put_region([0, 0, 0], vec![1; 100]);
    assert_eq!(tx.commit(5).unwrap(), 1);
    assert_eq!(s.manifest().unwrap(), &before);
    // 只改一个域时，其余文件继续引用旧代文件。
    let mut tx = s.begin_commit();
    tx.put_domain("chests", vec![9; 40]);
    assert_eq!(tx.commit(6).unwrap(), 2);
    let m = s.manifest().unwrap();
    assert_eq!(m.regions[&[0, 0, 0]].name, "r.0.0.0.1.mwr");
    assert_eq!(m.domains["chests"].name, "state.chests.2.mws");
}

#[test]
fn keeps_two_generations_and_collects_the_rest() {
    let mut s = fresh();
    for n in 1..=5 {
        commit_gen(&mut s, n).unwrap();
    }
    let names = s.into_io().list().unwrap();
    assert!(names.contains(&"save.5.manifest".to_string()));
    assert!(names.contains(&"save.4.manifest".to_string()));
    assert!(!names
        .iter()
        .any(|n| n == "save.3.manifest" || n == "world.3.txt"));
    assert!(!names.iter().any(|n| n.ends_with(".tmp")));
}

#[test]
fn removed_domain_is_dropped_but_others_are_inherited() {
    let mut s = fresh();
    commit_gen(&mut s, 2).unwrap();
    let mut tx = s.begin_commit();
    tx.remove_domain("machines");
    tx.commit(1).unwrap();
    assert!(s.read_domain("machines").unwrap().is_none());
    assert!(s.read_domain("chests").unwrap().is_some());
}

#[test]
fn damaged_newest_generation_falls_back_to_previous() {
    let mut s = fresh();
    commit_gen(&mut s, 1).unwrap();
    commit_gen(&mut s, 2).unwrap();
    let mut io = s.into_io();
    let name = "state.chests.2.mws";
    let mut bytes = io.read(name).unwrap();
    bytes[0] ^= 1;
    io.remove(name).unwrap();
    io.write_file(name, &bytes).unwrap();
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.generation(), 1);
    assert_eq!(s.problems().len(), 1);
    assert_eq!(s.read_domain("chests").unwrap().unwrap(), vec![1; 40]);
}

#[test]
fn only_managed_names_are_ever_removed() {
    let mut s = fresh();
    commit_gen(&mut s, 1).unwrap();
    let mut io = s.into_io();
    for n in [
        "player.json",
        "map.bin",
        "state.legacy.mws",
        "r.0.0.0.mwr",
        "world.txt",
    ] {
        io.write_file(n, b"x").unwrap();
    }
    io.write_file("save.0.manifest.tmp", b"junk").unwrap();
    io.write_file("r.9.9.9.0.mwr", b"orphan").unwrap();
    let mut s = GenStore::open(io).unwrap();
    assert_eq!(s.cleanup_orphans().unwrap(), 2);
    let names = s.into_io().list().unwrap();
    for n in [
        "player.json",
        "map.bin",
        "state.legacy.mws",
        "r.0.0.0.mwr",
        "world.txt",
    ] {
        assert!(names.contains(&n.to_string()), "{n}");
    }
    assert!(!is_managed("player.json") && is_managed("r.-1.0.3.7.mwr"));
}

#[test]
fn read_only_open_changes_nothing() {
    let mut s = fresh();
    commit_gen(&mut s, 1).unwrap();
    let mut io = s.into_io();
    io.write_file("state.x.9.mws.tmp", b"junk").unwrap();
    let before = io.list().unwrap();
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.into_io().list().unwrap(), before);
}

/// 对第 `target` 代提交里的每个操作序号注入崩溃：读档结果必须恰好是上一代或这一代。
fn crash_everywhere(target: u8, tear: Tear) {
    let mut base = fresh();
    for n in 1..target {
        commit_gen(&mut base, n).unwrap();
    }
    let old = digest(&base);
    let mut probe = GenStore::open(base.into_io().restart(Tear::Empty)).unwrap();
    let io = probe_io(&mut probe);
    let mut full = GenStore::open(io.clone()).unwrap();
    commit_gen(&mut full, target).unwrap();
    let new = digest(&full);
    let full_io = full.into_io();
    let total = full_io.ops() - io.ops();
    // 提交点：最后一次 fsync_dir（清单改名之后）。回收的删除发生在它之后。
    let log = &full_io.log()[io.ops()..];
    let commit_point = log.iter().rposition(|k| *k == "fsync_dir").unwrap();
    assert!(total > 6 && commit_point >= 5);
    for k in 0..=total {
        let mut io = io.clone();
        let at = io.ops() + k;
        io.crash_at(at);
        let mut s = GenStore::open(io).unwrap();
        let _ = commit_gen(&mut s, target);
        let back =
            GenStore::open(s.into_io().restart(tear)).unwrap_or_else(|e| panic!("k={k}: {e}"));
        let got = digest(&back);
        // 清单目录项落盘之前崩溃必须读到上一代；之后必须读到新一代；绝不是第三种结果。
        let (want, gen) = if k <= commit_point {
            (&old, target - 1)
        } else {
            (&new, target)
        };
        assert!(
            &got == want,
            "k={k}（提交点 {commit_point}）读到了不该有的状态"
        );
        assert_eq!(back.generation(), u64::from(gen), "k={k}");
    }
}

fn probe_io(s: &mut GenStore<FaultIo>) -> FaultIo {
    std::mem::replace(s, GenStore::open(FaultIo::new()).unwrap()).into_io()
}

#[test]
fn crash_at_every_step_yields_old_or_new_generation() {
    for target in [1, 2, 3, 4] {
        crash_everywhere(target, Tear::Empty);
    }
}

#[test]
fn torn_writes_never_mix_generations() {
    for target in [2, 3] {
        crash_everywhere(target, Tear::Half);
    }
}
