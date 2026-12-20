//! 开发期旧程序保护：清单将出现额外维度（版本 3）前，`world.txt` 桩先升到版本 3。

use mw_save::generation::{FaultIo, GenStore, SaveIo, Tear};
use mw_save::{is_generational_stub, GENERATIONAL_STUB};

const STUB3: &str = "mw-world-save 3\nlayout manifest\n";

fn with_stub() -> FaultIo {
    let mut io = FaultIo::new();
    io.write_file("world.txt", GENERATIONAL_STUB.as_bytes())
        .unwrap();
    io.fsync_file("world.txt").unwrap();
    io.fsync_dir().unwrap();
    let mut s = GenStore::open(io).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.commit(0).unwrap();
    s.into_io()
}

fn add_dim(io: FaultIo) -> FaultIo {
    let mut s = GenStore::open(io).unwrap();
    let mut tx = s.begin_commit();
    tx.put_region_in("base-nether", [0, 0, 0], vec![5; 20]);
    let _ = tx.commit(1);
    s.into_io()
}

fn stub(io: &FaultIo) -> String {
    String::from_utf8(io.read("world.txt").unwrap()).unwrap()
}

#[test]
fn main_only_commits_keep_stub_version_2() {
    let mut s = GenStore::open(with_stub()).unwrap();
    let mut tx = s.begin_commit();
    tx.put_domain("a", vec![1]);
    tx.commit(1).unwrap();
    assert_eq!(stub(&s.into_io()), GENERATIONAL_STUB);
}

#[test]
fn first_extra_dimension_raises_stub_and_both_stubs_are_recognised() {
    let io = add_dim(with_stub());
    assert_eq!(stub(&io), STUB3);
    assert!(is_generational_stub(STUB3) && is_generational_stub(GENERATIONAL_STUB));
    assert!(!is_generational_stub("mw-world-save 1\nseed 1\n"));
    assert!(!io.list().unwrap().iter().any(|n| n == "world.txt.tmp"));
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.generation(), 2);
}

#[test]
fn stub_never_lags_behind_a_committed_version_3_manifest() {
    let b = with_stub();
    let total = add_dim(b.clone()).ops() - b.ops();
    for k in 0..total {
        let mut io = b.clone();
        io.crash_at(b.ops() + k);
        let crashed = add_dim(io);
        for tear in [Tear::Empty, Tear::Half] {
            let r = crashed.restart(tear);
            let s = GenStore::open(r.clone()).unwrap();
            let has_v3 = s.manifest().unwrap().gen == 2;
            // 旧程序据桩判断：版本 3 清单出现时，桩一定已经是版本 3。
            if has_v3 {
                assert_eq!(stub(&r), STUB3, "k={k}");
            }
            assert!(is_generational_stub(&stub(&r)), "k={k}");
        }
    }
}
