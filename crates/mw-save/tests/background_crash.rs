//! 后台写盘线程在任意 I/O 操作处崩溃：读档只会得到上一代或新一代，不混读。

mod background_common;
use background_common::*;
use mw_save::background::Saver;
use mw_save::generation::{FaultIo, GenStore, SaveIo, Tear};
use std::sync::Arc;

type Digest = Vec<(String, Vec<u8>)>;

fn digest(s: &GenStore<FaultIo>) -> Digest {
    let mut out = vec![("meta".into(), s.read_meta().unwrap().unwrap())];
    let m = s.manifest().unwrap();
    for d in m.domains.keys() {
        out.push((format!("d:{d}"), s.read_domain(d).unwrap().unwrap()));
    }
    for r in m.regions.keys() {
        out.push((format!("r:{r:?}"), s.read_region(*r).unwrap().unwrap()));
    }
    out
}

fn base() -> FaultIo {
    let mut s = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\nv 1\n".to_vec());
    tx.put_domain("chests", vec![1; 16]);
    tx.put_domain("machines", vec![1; 16]);
    tx.commit(0).unwrap();
    s.into_io()
}

/// 第二代：改元数据、一个域、删一个域、跨两个区域的三个区块。
fn run_gen2(io: FaultIo) -> FaultIo {
    let mut sv = Saver::new(GenStore::open(io).unwrap());
    sv.stage_meta(Arc::from(b"seed 1\nv 2\n".to_vec()));
    sv.stage_domain("chests", Arc::from(vec![2u8; 16]));
    sv.stage_remove_domain("machines");
    sv.stage_chunk(pos(1), chunk(1));
    sv.stage_chunk(pos(2), chunk(2));
    sv.stage_chunk(pos(40), chunk(3));
    let _ = sv.barrier(&to_saved(), 2);
    sv.finish().into_io()
}

#[test]
fn crash_at_every_io_step_reads_old_or_new_generation() {
    let b = base();
    let old = digest(&GenStore::open(b.clone()).unwrap());
    let done = run_gen2(b.clone());
    assert!(!done.crashed());
    let new = digest(&GenStore::open(done.clone()).unwrap());
    assert_ne!(old, new);
    let total = done.ops() - b.ops();
    assert!(total > 6);
    for k in 0..total {
        for tear in [Tear::Empty, Tear::Half] {
            let mut io = b.clone();
            io.crash_at(b.ops() + k);
            let crashed = run_gen2(io);
            assert!(crashed.crashed(), "k={k}");
            let got = digest(&GenStore::open(crashed.restart(tear)).unwrap());
            assert!(got == old || got == new, "k={k} {tear:?} 混读");
        }
    }
}

#[test]
fn crash_then_retry_with_fresh_writer_commits_everything() {
    let b = base();
    let mut io = b.clone();
    io.crash_at(b.ops() + 3);
    let crashed = run_gen2(io).restart(Tear::Half);
    let done = run_gen2(crashed);
    let s = GenStore::open(done).unwrap();
    assert_eq!(s.read_domain("chests").unwrap().unwrap(), vec![2; 16]);
    assert!(s.read_domain("machines").unwrap().is_none());
    assert_eq!(s.manifest().unwrap().regions.len(), 2);
}

#[test]
fn unmanaged_sidecar_files_survive_background_commits() {
    let mut b = base();
    for n in ["player.json", "map.bin", "vitals.txt"] {
        b.write_file(n, b"x").unwrap();
    }
    b.fsync_dir().unwrap();
    let done = run_gen2(b);
    for n in ["player.json", "map.bin", "vitals.txt"] {
        assert!(done.len(n).unwrap().is_some(), "{n} 被误删");
    }
}
