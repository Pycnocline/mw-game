//! 命令幂等、注册表句柄、快照缓存与跨线程读取（验收 4、6、9）。

use mw_runtime::{
    BuildError, Builder, CommandError, Handle, Module, ModuleSet, NameTable, RawCmd, RegistryError,
    System, Wake, WorldConfig,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

struct AccSys {
    id: &'static str,
    val: u64,
    snaps: Option<Arc<AtomicU64>>,
}
impl System for AccSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.id
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let delta = u64::from_le_bytes(payload.try_into().map_err(|_| "bad payload")?);
        self.val += delta;
        Ok(self.val.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        if let Some(s) = &self.snaps {
            s.fetch_add(1, Ordering::Relaxed);
        }
        self.val
    }
    fn save(&self) -> Vec<u8> {
        self.val.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        let val = u64::from_le_bytes(bytes.try_into().map_err(|_| "bad bytes")?);
        Ok(Self {
            id: self.id,
            val,
            snaps: self.snaps.clone(),
        })
    }
}

struct AccMod(&'static str, Option<Arc<AtomicU64>>);
impl Module for AccMod {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(AccSys {
            id: self.0,
            val: 0,
            snaps: self.1.clone(),
        })
    }
}

#[test]
fn command_idempotency_and_snapshot_caching() {
    let snaps = Arc::new(AtomicU64::new(0));
    let mut set = ModuleSet::new();
    set.add(AccMod("base:acc", Some(snaps.clone())));
    let mut w = set.build(WorldConfig::default()).unwrap();
    assert_eq!(snaps.load(Ordering::Relaxed), 1);

    for _ in 0..100 {
        w.step().unwrap();
    }
    assert_eq!(snaps.load(Ordering::Relaxed), 1);
    assert_eq!(w.snapshot::<u64>(), Some((0, &0)));

    let cmd = RawCmd {
        player: 7,
        op: 42,
        expected_revision: 0,
        target: "base:acc".into(),
        payload: 5_u64.to_le_bytes().to_vec(),
    };
    let r1 = w.submit(cmd.clone()).unwrap();
    let r2 = w.submit(cmd).unwrap();
    assert_eq!(r1, r2);
    assert_eq!(r1.revision, 1);
    assert_eq!(w.snapshot::<u64>(), Some((1, &5)));

    let conflict = RawCmd {
        player: 7,
        op: 42,
        expected_revision: 1,
        target: "base:acc".into(),
        payload: 6_u64.to_le_bytes().to_vec(),
    };
    assert_eq!(w.submit(conflict), Err(CommandError::Conflict));

    let stale = RawCmd {
        player: 7,
        op: 43,
        expected_revision: 0,
        target: "base:acc".into(),
        payload: 1_u64.to_le_bytes().to_vec(),
    };
    assert_eq!(
        w.submit(stale),
        Err(CommandError::Stale {
            expected: 0,
            actual: 1
        })
    );

    let (rev, val) = w.snapshot::<u64>().map(|(r, v)| (r, *v)).unwrap();
    let h = std::thread::spawn(move || (rev, val));
    assert_eq!(h.join().unwrap(), (1, 5));
}

#[test]
fn registry_handles_and_remapping() {
    struct RegMod(&'static str, &'static str, &'static str);
    impl Module for RegMod {
        fn id(&self) -> &'static str {
            self.0
        }
        fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
            b.registry().kind(self.1);
            b.registry().ids(self.1, [self.2.to_owned()])?;
            Ok(())
        }
    }

    let mut s1 = ModuleSet::new();
    s1.add(RegMod("base:m1", "item", "base:b"))
        .add(RegMod("base:m2", "item", "base:a"));
    let w1 = s1.build(WorldConfig::default()).unwrap();

    let mut s2 = ModuleSet::new();
    s2.add(RegMod("base:m2", "item", "base:a"))
        .add(RegMod("base:m1", "item", "base:b"));
    let w2 = s2.build(WorldConfig::default()).unwrap();

    assert_eq!(w1.handle("item", "base:a").unwrap().0, 0);
    assert_eq!(w1.handle("item", "base:b").unwrap().0, 1);
    assert_eq!(w1.names("item"), w2.names("item"));

    let old = NameTable::from_names(vec!["base:b".into()]).unwrap();
    assert_eq!(
        old.remap_to(w1.names("item").unwrap()),
        vec![Some(Handle(1))]
    );

    let mut dup = ModuleSet::new();
    dup.add(RegMod("base:m1", "block", "base:chest"))
        .add(RegMod("base:m2", "item", "base:chest"));
    assert!(matches!(
        dup.build(WorldConfig::default()),
        Err(BuildError::Registry(RegistryError::DuplicateId { .. }))
    ));
}
