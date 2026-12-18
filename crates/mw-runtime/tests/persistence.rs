//! 存档往返、缺模块域保留、版本迁移、未来版本拒绝与关闭模块（验收 7、8）。

use mw_migrate::{Context as MigCtx, MigrateError, Migration, Payload, Scope};
use mw_runtime::{
    BuildError, Builder, Module, ModuleSet, RawCmd, SaveError, System, Wake, WorldConfig,
};
use mw_save::StateStore;
use std::collections::BTreeMap;

#[derive(Default)]
struct MemStore(BTreeMap<String, Vec<u8>>);
impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, mw_save::SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), mw_save::SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct ValSys(&'static str, u32, u64);
impl System for ValSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.0
    }
    fn version(&self) -> u32 {
        self.1
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.2 += u64::from_le_bytes(payload.try_into().map_err(|_| "bad")?);
        Ok(self.2.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        self.2
    }
    fn save(&self) -> Vec<u8> {
        self.2.to_le_bytes().to_vec()
    }
    fn restore(&self, ver: u32, bytes: &[u8]) -> Result<Self, String> {
        if ver != self.1 {
            return Err("version mismatch".into());
        }
        Ok(Self(
            self.0,
            self.1,
            u64::from_le_bytes(bytes.try_into().map_err(|_| "bad")?),
        ))
    }
}

struct ValMod(&'static str, u32);
impl Module for ValMod {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(ValSys(self.0, self.1, 0))
    }
}

struct DepMod(&'static str, &'static str);
impl Module for DepMod {
    fn id(&self) -> &'static str {
        self.0
    }
    fn after(&self) -> &[&'static str] {
        std::slice::from_ref(&self.1)
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(ValSys(self.0, 1, 7))
    }
}

#[test]
fn save_roundtrip_kept_domains_migration_and_disable() {
    let mut store = MemStore::default();
    let mut full = ModuleSet::new();
    full.add(ValMod("base:core", 1))
        .add(ValMod("base:extra", 1));
    let mut w = full.build(WorldConfig::default()).unwrap();
    w.submit(RawCmd {
        player: 1,
        op: 1,
        expected_revision: 0,
        target: "base:extra".into(),
        payload: 99_u64.to_le_bytes().to_vec(),
    })
    .unwrap();
    let expected_digest = w.digest();
    w.save(&mut store).unwrap();

    let mut rt = ModuleSet::new();
    rt.add(ValMod("base:core", 1)).add(ValMod("base:extra", 1));
    let mut w_rt = rt.build(WorldConfig::default()).unwrap();
    assert_eq!(
        w_rt.load(&mut store).unwrap().kept_domains,
        Vec::<String>::new()
    );
    assert_eq!(w_rt.digest(), expected_digest);

    let raw_extra_before = store.0["base-extra"].clone();
    let mut trimmed = ModuleSet::new();
    trimmed
        .add(ValMod("base:core", 1))
        .add(ValMod("base:extra", 1))
        .disable("base:extra");
    let mut w_trimmed = trimmed.build(WorldConfig::default()).unwrap();
    let report = w_trimmed.load(&mut store).unwrap();
    assert_eq!(report.kept_domains, vec!["base:extra".to_string()]);
    for _ in 0..1000 {
        w_trimmed.step().unwrap();
    }
    w_trimmed.save(&mut store).unwrap();
    assert_eq!(store.0["base-extra"], raw_extra_before);

    struct V2Mod;
    impl Module for V2Mod {
        fn id(&self) -> &'static str {
            "base:core"
        }
        fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
            b.system(ValSys("base:core", 2, 0))?;
            struct V1ToV2;
            impl Migration for V1ToV2 {
                fn scope(&self) -> Scope {
                    Scope::State("base:core".into())
                }
                fn from(&self) -> u32 {
                    1
                }
                fn apply(&self, input: Payload, _: &MigCtx) -> Result<Payload, MigrateError> {
                    let Payload::State(bytes) = input else {
                        return Err(MigrateError::BadOutput);
                    };
                    let v = u64::from_le_bytes(bytes.as_slice().try_into().unwrap()) + 10;
                    Ok(Payload::State(v.to_le_bytes().to_vec()))
                }
            }
            b.migration(V1ToV2)
        }
    }
    let mut v2_set = ModuleSet::new();
    v2_set.add(V2Mod);
    let mut w_v2 = v2_set.build(WorldConfig::default()).unwrap();
    assert!(w_v2.load(&mut store).is_ok());
    assert_eq!(w_v2.snapshot::<u64>(), Some((0, &10)));
    w_v2.save(&mut store).unwrap();

    let mut v1_back = ModuleSet::new();
    v1_back.add(ValMod("base:core", 1));
    let mut w_v1 = v1_back.build(WorldConfig::default()).unwrap();
    assert!(matches!(
        w_v1.load(&mut store),
        Err(SaveError::FutureVersion { domain, found: 2, current: 1 }) if domain == "base:core"
    ));

    let mut re_enabled = ModuleSet::new();
    re_enabled
        .add(ValMod("base:core", 2))
        .add(ValMod("base:extra", 1));
    let mut w_re = re_enabled.build(WorldConfig::default()).unwrap();
    assert!(w_re.load(&mut store).is_ok());
    assert_eq!(w_re.snapshot_of::<u64>("base:extra"), Some((1, &99)));

    let mut dep = ModuleSet::new();
    dep.add(ValMod("base:core", 1))
        .add(DepMod("base:dep", "base:core"))
        .disable("base:core");
    assert_eq!(
        dep.build(WorldConfig::default()).err(),
        Some(BuildError::MissingAfter("base:core".into()))
    );
}

#[test]
fn missing_declared_domain_does_not_partially_restore() {
    let mut set = ModuleSet::new();
    set.add(ValMod("base:a", 1)).add(ValMod("base:b", 1));
    let mut w = set.build(WorldConfig::default()).unwrap();
    let mut s = MemStore::default();
    w.advance(71).unwrap();
    w.save(&mut s).unwrap();
    w.submit(RawCmd {
        player: 1,
        op: 1,
        target: "base:a".into(),
        expected_revision: 0,
        payload: 9u64.to_le_bytes().to_vec(),
    })
    .unwrap();
    w.advance(31).unwrap();
    let previous = w.digest();
    s.0.remove("base-b");
    assert!(matches!(w.load(&mut s), Err(SaveError::Restore{domain,..}) if domain=="base:b"));
    assert_eq!(w.digest(), previous);
}

#[test]
fn a_reactivated_timer_cannot_run_in_the_past() {
    let mut set = ModuleSet::new();
    set.add(ValMod("base:extra", 1));
    let mut store = MemStore::default();
    set.build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    let mut disabled = ModuleSet::new().build(WorldConfig::default()).unwrap();
    disabled.load(&mut store).unwrap();
    disabled.advance(5_000).unwrap();
    disabled.save(&mut store).unwrap();
    let mut w = set.build(WorldConfig::default()).unwrap();
    w.load(&mut store).unwrap();
    assert_eq!(w.next_wake_ms(), Some(5_001));
    assert_eq!(w.advance(1).unwrap().systems_run, 1);
    assert_eq!(w.now_ms(), 5_001);
}
