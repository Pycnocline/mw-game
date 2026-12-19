//! Edge-case tests for state framing, scope normalization, corruption policy,
//! numeric backup retention, and duplicate block rename rejection.

use mw_migrate::*;

const META: &str = "world.txt";
const TEXT: &str = "mw-world-save 1\nseed 42\nnames 2\nbase:air\nbase:stone\n";

fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

fn with_checksum(mut body: Vec<u8>) -> Vec<u8> {
    body.extend_from_slice(&fnv1a(&body).to_le_bytes());
    body
}

fn empty_mwst() -> Vec<u8> {
    with_checksum(b"MWST".to_vec())
}

fn runtime_meta_mwst(version: u32, rest: &[u8]) -> Vec<u8> {
    let mut body = b"MWST".to_vec();
    body.extend_from_slice(&version.to_le_bytes());
    body.extend_from_slice(rest);
    with_checksum(body)
}

fn runtime_mwst(version: u32, payload: &[u8]) -> Vec<u8> {
    let mut body = b"MWST".to_vec();
    body.extend_from_slice(&version.to_le_bytes());
    body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    body.extend_from_slice(payload);
    with_checksum(body)
}

fn base_fs() -> MemFs {
    let mut fs = MemFs::new();
    fs.files.insert(META.into(), TEXT.as_bytes().to_vec());
    fs
}

struct RuntimeStep {
    scope: Scope,
    from: u32,
    tag: u8,
}

impl Migration for RuntimeStep {
    fn scope(&self) -> Scope {
        self.scope.clone()
    }

    fn from(&self) -> u32 {
        self.from
    }

    fn apply(&self, input: Payload, _cx: &Context) -> Result<Payload, MigrateError> {
        let Payload::State(mut data) = input else {
            return Err(MigrateError::BadOutput);
        };
        data.push(self.tag);
        Ok(Payload::State(data))
    }
}

#[test]
fn valid_empty_mwst_is_preserved() {
    let mut fs = base_fs();
    let empty = empty_mwst();
    assert_eq!(empty.len(), 8);
    fs.files.insert("state.machines.mws".into(), empty.clone());
    fs.files
        .insert("state.base-empty.mws".into(), empty.clone());
    fs.files
        .insert("state.runtime-meta.mws".into(), empty.clone());

    let mut targets = current_targets();
    targets.states.insert("base-empty".into(), 1);
    targets.states.insert("runtime-meta".into(), 1);

    let probed = probe(&fs, &targets).unwrap();
    for entry in probed.files.iter().filter(|f| f.name.starts_with("state.")) {
        assert!(entry.checksum_ok, "{} should be valid", entry.name);
        assert_eq!(entry.version, None, "{} should have no version", entry.name);
    }

    let report = migrate(&mut fs, &builtin(), &targets, &Options::default());
    assert_eq!(report.outcome, Outcome::NoOp);
    assert!(report.quarantined.is_empty());
    assert_eq!(fs.writes(), 0);
    assert_eq!(fs.read("state.machines.mws").unwrap(), empty);
    assert_eq!(fs.read("state.base-empty.mws").unwrap(), empty);
    assert_eq!(fs.read("state.runtime-meta.mws").unwrap(), empty);
}

#[test]
fn runtime_state_u32_version_and_scope_normalization() {
    let mut fs = base_fs();
    let file = "state.base-foo.mws";
    let initial_payload = b"hello";
    fs.files
        .insert(file.into(), runtime_mwst(256, initial_payload));

    let mut reg = builtin();
    // Register with colon syntax while the save file uses hyphen syntax.
    reg.add(Box::new(RuntimeStep {
        scope: Scope::State("base:foo".into()),
        from: 256,
        tag: 0xAA,
    }))
    .unwrap();
    // Duplicate detection must treat colon and hyphen keys as identical.
    assert!(matches!(
        reg.add(Box::new(RuntimeStep {
            scope: Scope::State("base-foo".into()),
            from: 256,
            tag: 0xBB,
        })),
        Err(MigrateError::Duplicate)
    ));
    // Planning works in both directions.
    assert_eq!(
        reg.plan(&Scope::State("base-foo".into()), 256, 257)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        reg.plan(&Scope::State("base:foo".into()), 256, 257)
            .unwrap()
            .len(),
        1
    );

    let mut targets = current_targets();
    targets.states.insert("base:foo".into(), 257);

    let report = migrate(&mut fs, &reg, &targets, &Options::default());
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.migrated, [file]);
    assert_eq!(report.steps_applied, 1);

    let mut expected_payload = initial_payload.to_vec();
    expected_payload.push(0xAA);
    assert_eq!(fs.read(file).unwrap(), runtime_mwst(257, &expected_payload));

    // Also verify base-* domain framing rejects mismatched payload length.
    let mut bad_domain = b"MWST".to_vec();
    bad_domain.extend_from_slice(&1u32.to_le_bytes());
    bad_domain.extend_from_slice(&9u32.to_le_bytes());
    bad_domain.extend_from_slice(b"short");
    let bad_domain = with_checksum(bad_domain);
    let mut bad_fs = base_fs();
    bad_fs.files.insert("state.base-bad.mws".into(), bad_domain);
    let probed = probe(&bad_fs, &current_targets()).unwrap();
    let entry = probed
        .files
        .iter()
        .find(|f| f.name == "state.base-bad.mws")
        .unwrap();
    assert_eq!(entry.version, Some(1));
    assert!(!entry.checksum_ok);

    // Verify runtime-meta uses [version: u32 LE][rest] with no payload_len prefix.
    let mut meta_body = Vec::new();
    meta_body.extend_from_slice(&1234u64.to_le_bytes()); // now_ms
    meta_body.extend_from_slice(&0u64.to_le_bytes()); // dropped_events
    let mut meta_fs = base_fs();
    meta_fs.files.insert(
        "state.runtime-meta.mws".into(),
        runtime_meta_mwst(1, &meta_body),
    );
    let mut meta_reg = builtin();
    meta_reg
        .add(Box::new(RuntimeStep {
            scope: Scope::State("runtime-meta".into()),
            from: 1,
            tag: 0x55,
        }))
        .unwrap();
    let mut meta_targets = current_targets();
    meta_targets.states.insert("runtime-meta".into(), 2);
    let report = migrate(&mut meta_fs, &meta_reg, &meta_targets, &Options::default());
    assert_eq!(report.outcome, Outcome::Migrated);
    let mut expected_meta = meta_body;
    expected_meta.push(0x55);
    assert_eq!(
        meta_fs.read("state.runtime-meta.mws").unwrap(),
        runtime_meta_mwst(2, &expected_meta)
    );
}

#[test]
fn corrupt_high_version_byte_is_quarantined_not_too_new() {
    let mut fs = base_fs();
    let file = "state.machines.mws";
    // Corrupt version byte 0xFF with an invalid checksum.
    let corrupt = vec![b'M', b'W', b'S', b'T', 0xFF, 0x00, 0x01, 0x02, 0x03, 0x04];
    fs.files.insert(file.into(), corrupt.clone());

    let targets = current_targets();
    let abort_opt = Options {
        corrupt: CorruptPolicy::Abort,
        ..Options::default()
    };
    assert!(matches!(
        migrate(&mut fs, &builtin(), &targets, &abort_opt).outcome,
        Outcome::RolledBack(_)
    ));
    assert_eq!(fs.writes(), 0);

    let report = migrate(&mut fs, &builtin(), &targets, &Options::default());
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.quarantined, ["state.machines.mws.corrupt"]);
    assert_eq!(fs.read("state.machines.mws.corrupt").unwrap(), corrupt);
}

#[test]
fn backup_retention_sorts_numerically() {
    let mut fs = base_fs();
    for name in [
        "backup.v2.9999/world.txt",
        "backup.v2.10000/world.txt",
        "backup.v2.10001/world.txt",
        "backup.v2.10002/world.txt",
    ] {
        fs.files.insert(name.into(), TEXT.as_bytes().to_vec());
    }

    let v10_text = "mw-world-save 10\nseed 42\nnames 2\nbase:air\nbase:stone\n";
    fs.files.insert(META.into(), v10_text.as_bytes().to_vec());
    let mut reg = builtin();
    reg.add(Box::new(RenameBlocks {
        from: 10,
        renames: vec![("base:stone".into(), "base:rock".into())],
    }))
    .unwrap();
    let mut targets = current_targets();
    targets.meta = 11;
    let opts = Options {
        stamp: 1,
        keep_backups: 3,
        ..Options::default()
    };

    let report = migrate(&mut fs, &reg, &targets, &opts);
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.backup.as_deref(), Some("backup.v10.0001"));
    assert_eq!(
        fs.list().unwrap(),
        [
            "backup.v10.0001/world.txt",
            "backup.v2.10001/world.txt",
            "backup.v2.10002/world.txt",
            META,
        ]
    );
}

#[test]
fn rename_blocks_rejects_duplicate_target_name() {
    let mut reg = builtin();
    reg.add(Box::new(RenameBlocks {
        from: 1,
        renames: vec![("base:stone".into(), "base:air".into())],
    }))
    .unwrap();

    let mut fs = base_fs();
    let mut targets = current_targets();
    targets.meta = 2;
    let report = migrate(&mut fs, &reg, &targets, &Options::default());
    assert!(
        matches!(report.outcome, Outcome::RolledBack(ref msg) if msg.contains("BadOutput")),
        "unexpected outcome: {:?}",
        report.outcome
    );
    assert_eq!(fs.read(META).unwrap(), TEXT.as_bytes());
}
