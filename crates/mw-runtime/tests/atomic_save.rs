//! 双缓冲原子存档、失败重试、校验和拒绝、旧版升级与畸形元数据防御测试。

use mw_runtime::{
    BuildError, Builder, Module, ModuleSet, RawCmd, SaveError, StateStore, System, Wake,
    WorldConfig, Writer,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct FaultStore {
    data: BTreeMap<String, Vec<u8>>,
    fail_on: Option<String>,
    writes: Vec<String>,
    reads: Vec<String>,
}

impl StateStore for FaultStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, mw_save::SaveError> {
        self.reads.push(domain.to_owned());
        Ok(self.data.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), mw_save::SaveError> {
        self.writes.push(domain.to_owned());
        if self.fail_on.as_deref() == Some(domain) {
            return Err(mw_save::SaveError::Corrupt(format!("injected:{domain}")));
        }
        self.data.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct Counter(&'static str, u64);
impl System for Counter {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.0
    }
    fn version(&self) -> u32 {
        1
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.1 += u64::from_le_bytes(payload.try_into().map_err(|_| "bad")?);
        Ok(self.1.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        self.1
    }
    fn save(&self) -> Vec<u8> {
        self.1.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(
            self.0,
            u64::from_le_bytes(bytes.try_into().map_err(|_| "bad")?),
        ))
    }
}

struct CounterMod(&'static str);
impl Module for CounterMod {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Counter(self.0, 0))
    }
}

fn add(w: &mut mw_runtime::World, target: &str, op: u64, rev: u64, delta: u64) {
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision: rev,
        target: target.into(),
        payload: delta.to_le_bytes().to_vec(),
    })
    .unwrap();
}

fn pair_world() -> mw_runtime::World {
    let mut set = ModuleSet::new();
    set.add(CounterMod("base:a")).add(CounterMod("base:b"));
    set.build(WorldConfig::default()).unwrap()
}

fn trimmed_world() -> mw_runtime::World {
    let mut set = ModuleSet::new();
    set.add(CounterMod("base:a"))
        .add(CounterMod("base:b"))
        .disable("base:b");
    set.build(WorldConfig::default()).unwrap()
}

fn legacy_v1_meta(now_ms: u64, domains: &[(&str, u64, Option<u64>)]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(1).u64(now_ms).u64(0).u32(0).u32(0);
    w.u32(domains.len() as u32);
    for (name, _, _) in domains {
        w.str(name);
    }
    w.u32(domains.len() as u32);
    for (name, rev, due) in domains {
        w.str(name).u64(*rev);
        let (flag, at) = due.map_or((0, 0), |t| (1, t));
        w.u8(flag).u64(at);
    }
    w.finish()
}

fn meta_version(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

#[test]
fn mid_save_failure_and_meta_failure_preserve_committed_generation_and_retry_uses_inactive_slot() {
    let mut store = FaultStore::default();
    let mut w = pair_world();
    add(&mut w, "base:a", 1, 0, 10);
    add(&mut w, "base:b", 2, 0, 20);
    w.save(&mut store).unwrap();
    let gen1_digest = w.digest();
    let gen1_a = store.data["base-a"].clone();
    let gen1_b = store.data["base-b"].clone();
    let gen1_meta = store.data["runtime-meta"].clone();
    assert_eq!(meta_version(&gen1_meta), 3);

    // 在第二代写第二个域时失败：已提交的第一代完全不受影响。
    add(&mut w, "base:a", 3, 1, 100);
    add(&mut w, "base:b", 4, 1, 200);
    store.fail_on = Some("base-b_alt".into());
    assert!(matches!(w.save(&mut store), Err(SaveError::Store(_))));
    assert_eq!(store.data["base-a"], gen1_a);
    assert_eq!(store.data["base-b"], gen1_b);
    assert_eq!(store.data["runtime-meta"], gen1_meta);

    let mut reloaded = pair_world();
    reloaded.load(&mut store).unwrap();
    assert_eq!(reloaded.digest(), gen1_digest);

    // 重试时在提交 runtime-meta 时失败：仍只写备用槽位。
    let alt = ["base-a_alt", "base-b_alt", "runtime-meta"];
    store.writes.clear();
    store.fail_on = Some("runtime-meta".into());
    assert!(matches!(w.save(&mut store), Err(SaveError::Store(_))));
    assert_eq!(store.writes, alt);
    assert_eq!(store.data["base-a"], gen1_a);
    assert_eq!(store.data["base-b"], gen1_b);
    assert_eq!(store.data["runtime-meta"], gen1_meta);

    // 恢复正常后再次重试：仍然写入 slot 1，最后提交 runtime-meta。
    store.writes.clear();
    store.fail_on = None;
    w.save(&mut store).unwrap();
    assert_eq!(store.writes, alt);
    assert_eq!(store.data["base-a"], gen1_a);
    assert_eq!(store.data["base-b"], gen1_b);

    let mut gen2 = pair_world();
    gen2.load(&mut store).unwrap();
    assert_eq!(gen2.digest(), w.digest());
    assert_eq!(gen2.snapshot_of::<u64>("base:a"), Some((2, &110)));
    assert_eq!(gen2.snapshot_of::<u64>("base:b"), Some((2, &220)));

    // 下一代应切回 slot 0。
    store.writes.clear();
    add(&mut w, "base:a", 5, 2, 1);
    w.save(&mut store).unwrap();
    assert_eq!(store.writes, vec!["base-a", "base-b", "runtime-meta"]);
}

#[test]
fn corrupt_v2_active_domain_and_missing_meta_keep_world() {
    let mut store = FaultStore::default();
    let mut w = pair_world();
    add(&mut w, "base:a", 1, 0, 11);
    add(&mut w, "base:b", 2, 0, 22);
    w.advance(10).unwrap();
    w.save(&mut store).unwrap();
    add(&mut w, "base:a", 3, 1, 33);
    w.save(&mut store).unwrap(); // active slot is now 1 (_alt)

    let mut victim = pair_world();
    add(&mut victim, "base:a", 9, 0, 777);
    victim.advance(55).unwrap();
    let before = victim.digest();

    let mut bad = store.data.clone();
    bad.get_mut("base-b_alt").unwrap()[0] ^= 0xff;
    let mut bad_store = FaultStore {
        data: bad,
        ..Default::default()
    };
    assert!(matches!(
        victim.load(&mut bad_store),
        Err(SaveError::Restore { domain, .. }) if domain == "base:b"
    ));
    assert_eq!(victim.digest(), before);

    let mut empty = FaultStore::default();
    assert!(victim.load(&mut empty).is_ok());
    assert_eq!(victim.digest(), before);
}

#[test]
fn kept_domain_preserves_slot_checksum_and_bytes_untouched() {
    let mut store = FaultStore::default();
    let mut w = pair_world();
    add(&mut w, "base:a", 1, 0, 5);
    add(&mut w, "base:b", 2, 0, 42);
    w.save(&mut store).unwrap();
    let kept_bytes = store.data["base-b"].clone();

    let mut trimmed = trimmed_world();
    assert_eq!(trimmed.load(&mut store).unwrap().kept_domains, ["base:b"]);

    store.reads.clear();
    store.writes.clear();
    add(&mut trimmed, "base:a", 3, 1, 7);
    trimmed.save(&mut store).unwrap();
    assert_eq!(store.data["base-b"], kept_bytes);
    assert!(!store.reads.iter().any(|k| k == "base-b"));
    assert!(!store.writes.iter().any(|k| k.starts_with("base-b")));

    let mut restored = pair_world();
    restored.load(&mut store).unwrap();
    assert_eq!(restored.snapshot_of::<u64>("base:a"), Some((2, &12)));
    assert_eq!(restored.snapshot_of::<u64>("base:b"), Some((1, &42)));
}

#[test]
fn legacy_v1_meta_loads_and_upgrades_to_v2_on_save() {
    let mut store = FaultStore::default();
    let mut dom_a = Writer::new();
    dom_a.u32(1).bytes(&50u64.to_le_bytes());
    let mut dom_b = Writer::new();
    dom_b.u32(1).bytes(&90u64.to_le_bytes());
    store.data.insert("base-a".into(), dom_a.finish());
    store.data.insert("base-b".into(), dom_b.finish());
    let v1_bytes = legacy_v1_meta(100, &[("base:a", 3, Some(101)), ("base:b", 4, Some(102))]);
    store.data.insert("runtime-meta".into(), v1_bytes);

    let mut trimmed = trimmed_world();
    assert_eq!(trimmed.load(&mut store).unwrap().kept_domains, ["base:b"]);
    assert_eq!(trimmed.snapshot_of::<u64>("base:a"), Some((3, &50)));

    store.writes.clear();
    trimmed.save(&mut store).unwrap();
    assert_eq!(meta_version(&store.data["runtime-meta"]), 3);
    assert_eq!(store.writes, vec!["base-a_alt", "runtime-meta"]);

    let mut full = pair_world();
    full.load(&mut store).unwrap();
    assert_eq!(full.snapshot_of::<u64>("base:a"), Some((3, &50)));
    assert_eq!(full.snapshot_of::<u64>("base:b"), Some((4, &90)));
}

fn build_meta(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(2).u64(0).u64(0);
    f(&mut w);
    w.finish()
}

#[test]
fn malformed_meta_guards_against_oom_and_duplicates() {
    let mut w = pair_world();
    let cases = [
        build_meta(|b| {
            b.u32(1).str("block").u32(u32::MAX);
        }),
        build_meta(|b| {
            b.u32(2).str("block").u32(0).str("block").u32(0);
            b.u32(0).u32(0).u32(0);
        }),
        build_meta(|b| {
            b.u32(0).u32(0).u32(2).str("base:a").str("base:a").u32(0);
        }),
        build_meta(|b| {
            b.u32(0).u32(0).u32(0).u32(2);
            for _ in 0..2 {
                b.str("base:a").u64(0).u8(0).u64(0).u8(0).u64(0);
            }
        }),
        build_meta(|b| {
            b.u32(0).u32(0).u32(0).u32(1);
            b.str("base:a").u64(0).u8(0).u64(0).u8(2).u64(0);
        }),
    ];
    for bytes in cases {
        let mut s = FaultStore::default();
        s.data.insert("runtime-meta".into(), bytes);
        assert!(matches!(w.load(&mut s), Err(SaveError::Format(_))));
    }
}
