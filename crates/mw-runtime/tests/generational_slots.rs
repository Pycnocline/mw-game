//! 存储声明“每次提交是不可变的一代”时，运行时域固定写主槽，旧的备用槽位被回收。

use mw_runtime::{
    BuildError, Builder, Module, ModuleSet, RawCmd, StateStore, System, Wake, WorldConfig,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Store {
    data: BTreeMap<String, Vec<u8>>,
    generational: bool,
}

impl StateStore for Store {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, mw_save::SaveError> {
        Ok(self.data.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), mw_save::SaveError> {
        self.data.insert(d.to_owned(), b.to_vec());
        Ok(())
    }
    fn immutable_generations(&self) -> bool {
        self.generational
    }
    fn remove_state(&mut self, d: &str) -> Result<(), mw_save::SaveError> {
        self.data.remove(d);
        Ok(())
    }
}

struct Counter(u64);
impl System for Counter {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        "base:a"
    }
    fn version(&self) -> u32 {
        1
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, p: &[u8]) -> Result<Vec<u8>, String> {
        self.0 += u64::from_le_bytes(p.try_into().map_err(|_| "bad")?);
        Ok(self.0.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        self.0
    }
    fn save(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        Ok(Self(u64::from_le_bytes(b.try_into().map_err(|_| "bad")?)))
    }
}

struct M;
impl Module for M {
    fn id(&self) -> &'static str {
        "base:a"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Counter(0))
    }
}

fn world() -> mw_runtime::World {
    let mut set = ModuleSet::new();
    set.add(M);
    set.build(WorldConfig::default()).unwrap()
}

fn bump(w: &mut mw_runtime::World, op: u64, rev: u64) {
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision: rev,
        target: "base:a".into(),
        payload: 1u64.to_le_bytes().to_vec(),
    })
    .unwrap();
}

#[test]
fn generational_store_never_flips_to_the_alt_slot_and_reclaims_it() {
    let mut s = Store {
        generational: true,
        ..Store::default()
    };
    s.data
        .insert("base-a_alt".into(), b"stale-from-legacy".to_vec());
    let mut w = world();
    for i in 0..3 {
        bump(&mut w, i + 1, i);
        w.save(&mut s).unwrap();
        assert!(s.data.contains_key("base-a"));
        assert!(
            !s.data.contains_key("base-a_alt"),
            "第 {i} 次存档后备用槽位应被回收"
        );
    }
    // 读回最新状态。
    let mut back = world();
    back.load(&mut s).unwrap();
    assert_eq!(back.digest(), w.digest());
}

#[test]
fn ordinary_store_keeps_flipping_slots() {
    let mut s = Store::default();
    let mut w = world();
    bump(&mut w, 1, 0);
    w.save(&mut s).unwrap();
    bump(&mut w, 2, 1);
    w.save(&mut s).unwrap();
    assert!(s.data.contains_key("base-a") && s.data.contains_key("base-a_alt"));
}
