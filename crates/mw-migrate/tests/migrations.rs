use mw_migrate::*;
const META: &str = "world.txt";
const TEXT: &str = "mw-world-save 1\nseed 42\nnames 2\nbase:air\nbase:stone\n";
const STATE: &str = "state.machines.mws";
const OLD: &[u8] = &[77, 87, 83, 84, 1, 5, 0, 0, 0, 100, 169, 132, 199];
fn sample() -> MemFs {
    let mut f = MemFs::new();
    f.files.insert(META.into(), TEXT.as_bytes().to_vec());
    f
}
fn rename(from: u32) -> Box<dyn Migration> {
    Box::new(RenameBlocks {
        from,
        renames: vec![("base:stone".into(), "base:rock".into())],
    })
}
fn options() -> Options {
    Options {
        stamp: 42,
        ..Options::default()
    }
}
struct State(&'static str, bool);
impl Migration for State {
    fn scope(&self) -> Scope {
        Scope::State(self.0.into())
    }
    fn from(&self) -> u32 {
        1
    }
    fn apply(&self, input: Payload, cx: &Context) -> Result<Payload, MigrateError> {
        assert_eq!(cx.meta_text, TEXT);
        let Payload::State(mut b) = input else {
            return Err(MigrateError::BadOutput);
        };
        if self.1 {
            b[0] = 2
        }
        b.extend([0; 4]);
        Ok(Payload::State(b))
    }
}

#[test]
fn meta_rename_and_idempotence() {
    let mut f = sample();
    let mut t = current_targets();
    let mut reg = builtin();
    reg.add(rename(1)).unwrap();
    let options = options();
    assert_eq!(migrate(&mut f, &reg, &t, &options).outcome, Outcome::NoOp);
    assert_eq!(f.writes(), 0);
    t.meta = 2;
    let mut region = b"MWRG".to_vec();
    region.extend(1u32.to_le_bytes());
    region.extend([0; 4]);
    let sum = region.iter().fold(2166136261u32, |v, &b| {
        (v ^ u32::from(b)).wrapping_mul(16777619)
    });
    region.extend(sum.to_le_bytes());
    f.files.insert("r.0.0.0.mwr".into(), region.clone());
    f.files.insert("notes/a.txt".into(), vec![13]);
    let report = migrate(&mut f, &reg, &t, &options);
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.migrated, [META]);
    assert_eq!(report.backup.as_deref(), Some("backup.v1.0042"));
    assert_eq!(
        f.read(META).unwrap(),
        b"mw-world-save 2\nseed 42\nnames 2\nbase:air\nbase:rock\n"
    );
    assert_eq!(f.read("r.0.0.0.mwr").unwrap(), region);
    assert_eq!(f.read("backup.v1.0042/world.txt").unwrap(), TEXT.as_bytes());
    assert_eq!(f.read("backup.v1.0042/notes/a.txt").unwrap(), [13]);
    let before = f.files.clone();
    let writes = f.writes();
    assert_eq!(migrate(&mut f, &reg, &t, &options).outcome, Outcome::NoOp);
    assert_eq!(f.writes(), writes);
    assert_eq!(f.files, before);
}

#[test]
fn state_checksum_and_bad_output() {
    for ok in [true, false] {
        let mut f = sample();
        f.files.insert(STATE.into(), OLD.to_vec());
        let mut t = current_targets();
        t.states.insert("machines".into(), 2);
        let mut reg = builtin();
        reg.add(Box::new(State("machines", ok))).unwrap();
        let report = migrate(&mut f, &reg, &t, &options());
        if ok {
            assert_eq!(report.outcome, Outcome::Migrated);
            assert_eq!(
                f.read(STATE).unwrap(),
                [77, 87, 83, 84, 2, 5, 0, 0, 0, 0, 0, 0, 0, 13, 87, 151, 153]
            );
        } else {
            assert!(
                matches!(report.outcome,Outcome::RolledBack(ref why) if why.contains("BadOutput"))
            );
            assert_eq!(f.read(STATE).unwrap(), OLD);
        }
    }
}
#[test]
fn complete_chain_or_no_writes() {
    let mut reg = builtin();
    reg.add(rename(1)).unwrap();
    reg.add(rename(3)).unwrap();
    assert!(matches!(reg.add(rename(1)), Err(MigrateError::Duplicate)));
    assert!(matches!(
        reg.plan(&Scope::Meta, 1, 4),
        Err(MigrateError::NoPath { at: 2, .. })
    ));
    let mut f = sample();
    let mut t = current_targets();
    t.meta = 4;
    assert_eq!(
        migrate(&mut f, &reg, &t, &options()).outcome,
        Outcome::Refused(Refusal::NoPath {
            scope: Scope::Meta,
            at: 2
        })
    );
    assert_eq!(f.writes(), 0);
    t.meta = 3;
    reg.add(rename(2)).unwrap();
    assert_eq!(migrate(&mut f, &reg, &t, &options()).steps_applied, 2);
    assert!(f.read(META).unwrap().starts_with(b"mw-world-save 3\n"));
}
#[test]
fn reject_future_before_writes() {
    let mut f = sample();
    f.files.insert(META.into(), b"mw-world-save 9\n".to_vec());
    let mut t = current_targets();
    t.meta = 2;
    let before = f.files.clone();
    assert_eq!(
        migrate(&mut f, &builtin(), &t, &options()).outcome,
        Outcome::Refused(Refusal::TooNew {
            name: META.into(),
            found: 9,
            supported: 2
        })
    );
    assert_eq!(f.writes(), 0);
    assert_eq!(before, f.files);
}
#[test]
fn quarantine_or_abort() {
    let mut f = sample();
    let mut bad = OLD.to_vec();
    bad[12] ^= 1;
    f.files.insert(STATE.into(), bad.clone());
    let domain = "power-blocks";
    let path = "state.power-blocks.mws";
    f.files.insert(path.into(), OLD.to_vec());
    let mut t = current_targets();
    t.states.insert(domain.into(), 2);
    let mut r = builtin();
    r.add(Box::new(State(domain, true))).unwrap();
    let mut opt = options();
    opt.corrupt = CorruptPolicy::Abort;
    assert!(matches!(
        migrate(&mut f, &r, &t, &opt).outcome,
        Outcome::RolledBack(_)
    ));
    assert_eq!(f.writes(), 0);
    let report = migrate(&mut f, &r, &t, &options());
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.quarantined, ["state.machines.mws.corrupt"]);
    assert_eq!(f.read(&report.quarantined[0]).unwrap(), bad);
    assert_eq!(f.read(path).unwrap()[4], 2);
    for opt in [opt, options()] {
        let mut f = sample();
        f.files.insert(META.into(), b"bad".to_vec());
        assert!(matches!(
            migrate(&mut f, &r, &t, &opt).outcome,
            Outcome::Refused(Refusal::MetaCorrupt(_))
        ));
        assert_eq!(f.writes(), 0);
    }
}
#[test]
fn version_guard() {
    assert_eq!(current_targets().meta, mw_save::FORMAT_VERSION);
    builtin()
        .plan(&Scope::Meta, 1, mw_save::FORMAT_VERSION)
        .unwrap();
}
#[test]
fn backup_retention() {
    let mut f = sample();
    let mut r = builtin();
    r.add(rename(1)).unwrap();
    let mut t = current_targets();
    t.meta = 2;
    for stamp in 1..=4 {
        f.files.insert(META.into(), TEXT.as_bytes().to_vec());
        let o = Options { stamp, ..options() };
        assert_eq!(migrate(&mut f, &r, &t, &o).outcome, Outcome::Migrated);
    }
    assert_eq!(
        f.list().unwrap(),
        [
            "backup.v1.0002/world.txt",
            "backup.v1.0003/world.txt",
            "backup.v1.0004/world.txt",
            META
        ]
    );
}
