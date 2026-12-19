//! 运行时元数据损坏或过新时，存档回退槽 0 并隔离坏文件，不让之后的存档永久失败。

use mw_runtime::{
    BuildError, Builder, Module, ModuleSet, RawCmd, StateStore, System, Wake, WorldConfig,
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

fn saved_store() -> FaultStore {
    let mut store = FaultStore::default();
    let mut w = pair_world();
    add(&mut w, "base:a", 1, 0, 5);
    add(&mut w, "base:b", 2, 0, 42);
    w.advance(10).unwrap();
    w.save(&mut store).unwrap();
    store
}

fn assert_recovers(mut store: FaultStore, bad: Vec<u8>) {
    store.data.insert("runtime-meta".into(), bad.clone());
    let mut w = pair_world();
    add(&mut w, "base:a", 1, 0, 8);
    w.advance(20).unwrap();
    w.save(&mut store).expect("坏元数据不应让存档失败");
    assert_eq!(store.data["runtime-meta_corrupt"], bad);
    let mut back = pair_world();
    back.load(&mut store).unwrap();
    assert_eq!(back.snapshot_of::<u64>("base:a"), Some((1, &8)));
    // 再存一次走双缓冲，隔离文件保持不变。
    add(&mut w, "base:a", 3, 1, 1);
    w.save(&mut store).unwrap();
    assert_eq!(store.data["runtime-meta_corrupt"], bad);
}

#[test]
fn corrupt_meta_is_quarantined_and_next_save_succeeds() {
    let store = saved_store();
    assert_recovers(store, b"garbage".to_vec());
}

#[test]
fn too_new_meta_is_quarantined_and_next_save_succeeds() {
    let store = saved_store();
    let mut newer = store.data["runtime-meta"].clone();
    newer[..4].copy_from_slice(&999u32.to_le_bytes());
    assert_recovers(store, newer);
}

#[test]
fn missing_meta_loads_default_and_saves_fresh() {
    let mut store = FaultStore::default();
    let mut w = pair_world();
    assert!(w.load(&mut store).is_ok());
    add(&mut w, "base:a", 1, 0, 3);
    w.save(&mut store).unwrap();
    assert!(!store.data.contains_key("runtime-meta_corrupt"));
}

#[test]
fn corrupt_meta_keeps_trimmed_domain_by_slot_zero() {
    let mut store = saved_store();
    let kept = store.data["base-b"].clone();
    store
        .data
        .insert("runtime-meta".into(), b"garbage".to_vec());
    let trimmed = trimmed_world();
    trimmed.save(&mut store).expect("保留域按槽 0 认回");
    assert_eq!(store.data["base-b"], kept);
}
