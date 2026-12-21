//! 同一批次在每个文件边界中断，复开绝不能出现只有一个域升级的情况。
use super::*;
use mw_migrate::{migrate, recover, MemFs};
use mw_save::generation::{FaultIo, GenStore, Tear};

fn pair(v: u8) -> [Vec<u8>; 2] {
    [vec![v, 0, 0, 0, 0], vec![v.min(2), 0, 0, 0, 0]]
}

fn framed(b: &[u8]) -> Vec<u8> {
    let mut bytes = b"MWST".to_vec();
    bytes.extend(b);
    let sum = bytes.iter().fold(2166136261u32, |h, &v| {
        (h ^ u32::from(v)).wrapping_mul(16777619)
    });
    bytes.extend(sum.to_le_bytes());
    bytes
}

const NAMES: [&str; 2] = ["chests", "furnaces"];

#[test]
fn old_layout_recovers_the_pair_after_every_write() {
    let mut base = MemFs::new();
    base.files.insert(
        "world.txt".into(),
        b"mw-world-save 1\nseed 9\nnames 1\nbase:air\n".to_vec(),
    );
    let mut steps = vec![];
    for (i, name) in NAMES.into_iter().enumerate() {
        let mut b = pair(1)[i].clone();
        base.files.insert(format!("state.{name}.mws"), framed(&b));
        if name == "chests" {
            let after = chest::v1_to_v2(&b).unwrap();
            steps.push(Step {
                name,
                before: b,
                after: after.clone(),
            });
            b = after;
        }
        // 逐版本推进：箱子域从 2 经 3 到现行版本，熔炉域一步到位。
        let top = if name == "chests" { chest::VERSION } else { 2 };
        for v in b[0]..top {
            let after = pair(v + 1)[i].clone();
            steps.push(Step {
                name,
                before: std::mem::replace(&mut b, after.clone()),
                after,
            });
        }
    }
    let (reg, targets, opts) = plan(steps).unwrap();
    let run = |f: &mut MemFs| migrate(f, &reg, &targets, &opts);
    let mut done = base.clone();
    assert_eq!(run(&mut done).outcome, Outcome::Migrated);
    for at in 1..=done.writes() {
        let mut fs = base.clone();
        fs.crash_after_writes(at);
        run(&mut fs);
        let mut fs = fs.reopen();
        recover(&mut fs).unwrap();
        let got = NAMES.map(|n| fs.files[&format!("state.{n}.mws")].clone());
        assert!(
            got == pair(1).map(|b| framed(&b)) || got == pair(chest::VERSION).map(|b| framed(&b)),
            "写入 {at}"
        );
        assert!(!recover(&mut fs).unwrap());
    }
}

#[test]
fn torn_writes_never_publish_a_partial_pair() {
    let write = |s: &mut GenStore<FaultIo>, v| {
        let mut tx = s.begin_commit();
        tx.set_meta(b"world".to_vec());
        for (name, data) in NAMES.into_iter().zip(pair(v)) {
            tx.put_domain(name, data);
        }
        tx.commit(v.into())
    };
    let mut store = GenStore::open(FaultIo::new()).unwrap();
    write(&mut store, 1).unwrap();
    let io = store.into_io().restart(Tear::Empty);
    let mut full = GenStore::open(io.clone()).unwrap();
    write(&mut full, 3).unwrap();
    let ops = full.into_io().ops();
    for at in io.ops()..=ops {
        for tear in [Tear::Half, Tear::Empty] {
            let mut io = io.clone();
            io.crash_at(at);
            let mut store = GenStore::open(io).unwrap();
            let _ = write(&mut store, 3);
            let back = GenStore::open(store.into_io().restart(tear)).unwrap();
            let got = NAMES.map(|n| back.read_domain(n).unwrap().unwrap());
            assert_eq!(got, pair(if back.generation() == 1 { 1 } else { 3 }));
        }
    }
}
