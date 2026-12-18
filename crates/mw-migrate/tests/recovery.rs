use mw_migrate::*;
use std::cell::Cell;
use std::collections::BTreeMap;
const TEXT: &str = "mw-world-save 1\nseed 9\nnames 1\nbase:air\nextra 45\n";
const OLD: &[u8] = &[77, 87, 83, 84, 1, 5, 0, 0, 0, 100, 169, 132, 199];
type Files = BTreeMap<String, Vec<u8>>;

struct Advance {
    scope: Scope,
    calls: Cell<usize>,
    fail_at: usize,
}
impl Migration for Advance {
    fn from(&self) -> u32 {
        1
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn apply(&self, mut p: Payload, _: &Context) -> Result<Payload, MigrateError> {
        self.calls.set(self.calls.get() + 1);
        if self.calls.get() == self.fail_at {
            return Err(MigrateError::BadOutput);
        }
        match &mut p {
            Payload::Region(entries) => entries[0].data.push(77),
            Payload::State(b) => b[0] = 2,
            _ => return Err(MigrateError::BadOutput),
        }
        Ok(p)
    }
}
fn registry(fail_at: usize) -> Registry {
    let mut r = builtin();
    for scope in (0..4)
        .map(|i| Scope::State(format!("data{i}")))
        .chain([Scope::Region])
    {
        r.add(Box::new(Advance {
            scope,
            calls: Cell::new(0),
            fail_at,
        }))
        .unwrap()
    }
    r.add(Box::new(RenameBlocks {
        from: 1,
        renames: vec![],
    }))
    .unwrap();
    r
}
fn region(x: i32) -> Vec<u8> {
    let mut b = b"MWRG".to_vec();
    for v in [1, 1, x, 0, 0, 1] {
        b.extend(v.to_le_bytes())
    }
    b.push(15);
    let hash = b.iter().fold(2166136261u32, |v, &b| {
        (v ^ u32::from(b)).wrapping_mul(16777619)
    });
    b.extend(hash.to_le_bytes());
    b
}
fn initial(n: i32, m: i32) -> MemFs {
    let mut f = MemFs::new();
    f.files.insert("world.txt".into(), TEXT.as_bytes().to_vec());
    for i in 0..n {
        f.files.insert(format!("r.{i}.0.0.mwr"), region(8 * i));
    }
    for i in 0..m {
        f.files.insert(format!("state.data{i}.mws"), OLD.to_vec());
    }
    f
}
fn targets() -> Targets {
    Targets {
        region: 2,
        meta: 2,
        states: (0..4).map(|i| (format!("data{i}"), 2)).collect(),
    }
}
fn live(f: &MemFs) -> Files {
    f.files
        .iter()
        .filter(|(n, _)| !n.starts_with("backup."))
        .map(|(n, b)| (n.clone(), b.clone()))
        .collect()
}
#[test]
fn failed_step_or_write_restores_everything() {
    for failure in [2, 0] {
        let mut f = initial(3, 0);
        let before = f.files.clone();
        if failure == 0 {
            f.fail_on_write(3)
        }
        let report = migrate(&mut f, &registry(failure), &targets(), &Options::default());
        assert!(matches!(report.outcome, Outcome::RolledBack(_)));
        assert!(!report.recovery_required);
        assert_eq!(live(&f), before);
        for (name, b) in before {
            assert_eq!(f.read(&format!("backup.v1.0000/{name}")).unwrap(), b)
        }
    }
}

#[test]
fn restart_at_each_boundary() {
    let base = initial(3, 2);
    let mut success = base.clone();
    let run = |f: &mut MemFs| migrate(f, &registry(0), &targets(), &Options::default());
    assert_eq!(run(&mut success).outcome, Outcome::Migrated);
    let steps = success.writes();
    for at in 1..steps {
        let mut f = base.clone();
        f.crash_after_writes(at);
        let report = run(&mut f);
        assert!(report.recovery_required);
        assert!(f.list().is_err());
        let mut restored = f.reopen();
        assert!(recover(&mut restored).unwrap());
        assert_eq!(live(&restored), base.files);
        let count = restored.writes();
        assert!(!recover(&mut restored).unwrap());
        assert_eq!(restored.writes(), count);
    }
}
#[test]
fn generated_mix_has_only_two_outcomes() {
    let mut seed = 971u32;
    let mut draw = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed
    };
    for _ in 0..500 {
        let n = 1 + (draw() % 6) as i32;
        let mut f = initial(n, (draw() % 5) as i32);
        let mut complete = f.clone();
        let old = f.files.clone();
        assert_eq!(
            migrate(&mut complete, &registry(0), &targets(), &Options::default()).outcome,
            Outcome::Migrated
        );
        let fail = draw() % (n as u32 + 3);
        if draw() % 3 != 0 {
            f.fail_on_write(1 + draw() as usize % (complete.writes() + 1))
        }
        let r = migrate(
            &mut f,
            &registry(fail as usize),
            &targets(),
            &Options::default(),
        );
        assert!(!r.recovery_required);
        match r.outcome {
            Outcome::Migrated => assert_eq!(live(&f), live(&complete)),
            Outcome::RolledBack(_) => assert_eq!(live(&f), old),
            _ => panic!("{r:?}"),
        }
    }
}

#[test]
fn read_only_and_malformed_inputs() {
    for (name, b) in [
        ("r.0.0.0.mwr", region(0)),
        ("state.data0.mws", OLD.to_vec()),
    ] {
        for i in 0..b.len() {
            let mut bad = b.clone();
            bad[i] ^= 1;
            for bytes in [b[..i].to_vec(), bad] {
                let f = MemFs::from_files(BTreeMap::from([(name.into(), bytes)]));
                let a = probe(&f, &targets()).unwrap();
                assert_eq!(a, probe(&f, &targets()).unwrap());
                assert!(!a.files[0].checksum_ok);
                assert_eq!(f.writes(), 0);
            }
        }
    }
}
#[test]
fn unknown_paths_and_tampered_journal_fail_closed() {
    let mut f = initial(1, 0);
    f.files.insert(
        "migrate.journal".into(),
        b"backup.v1.0042\n../world.txt\nbegin\n".to_vec(),
    );
    assert!(matches!(recover(&mut f), Err(MigrateError::InvalidJournal)));
    assert_eq!(f.writes(), 0);
    f.files.insert(
        "migrate.journal".into(),
        b"backup.v1.0042\nworld.txt\nbegin\n".to_vec(),
    );
    assert!(matches!(recover(&mut f), Err(MigrateError::InvalidBackup)));
    assert_eq!(f.writes(), 0);
}
