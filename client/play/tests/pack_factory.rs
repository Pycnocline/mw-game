//! 玩法包工厂：每个维度各得一份独立实例，内置开关与额外包随工厂复制。

use mw_play::{GameplayPack, PackConfig, PackCtorFn, PackFactory};
use mw_runtime::StateStore;
use mw_save::SaveError;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Counter {
    saves: Arc<AtomicUsize>,
}

impl GameplayPack for Counter {
    fn id(&self) -> &'static str {
        "test:counter"
    }

    fn save(&mut self, _: &mut dyn StateStore) -> Vec<String> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }
}

struct Null;

impl StateStore for Null {
    fn read_state(&mut self, _: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(None)
    }
    fn write_state(&mut self, _: &str, _: &[u8]) -> Result<(), SaveError> {
        Ok(())
    }
}

/// 返回工厂和它造出的每个实例各自的保存计数器（按构造顺序）。
fn factory() -> (PackFactory, Arc<Mutex<Vec<Arc<AtomicUsize>>>>) {
    let made = Arc::new(Mutex::new(Vec::new()));
    let log = made.clone();
    let f = PackFactory::sandbox_only().with_pack(PackCtorFn::new(move || {
        let saves = Arc::new(AtomicUsize::new(0));
        log.lock().unwrap().push(saves.clone());
        Box::new(Counter { saves })
    }));
    (f, made)
}

#[test]
fn each_dimension_builds_its_own_instances() {
    let (f, made) = factory();
    let mut a = f.config_for("base:overworld");
    let mut b = f.config_for("base:nether");
    assert_eq!((a.packs.len(), b.packs.len()), (1, 1));
    assert_eq!(made.lock().unwrap().len(), 2);
    for _ in 0..3 {
        a.packs[0].save(&mut Null);
    }
    b.packs[0].save(&mut Null);
    let counts: Vec<_> = made
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.load(Ordering::SeqCst))
        .collect();
    assert_eq!(counts, [3, 1], "一个维度的推进不能影响另一个维度的包状态");
}

#[test]
fn repeated_calls_for_one_dimension_are_still_fresh() {
    let (f, made) = factory();
    let _first = f.config_for("base:overworld");
    let _second = f.config_for("base:overworld");
    assert_eq!(made.lock().unwrap().len(), 2);
}

#[test]
fn flags_are_copied_into_every_config() {
    let f = PackFactory::from_flags(true, false, true, false, true);
    for dim in ["base:overworld", "base:nether"] {
        let c = f.config_for(dim);
        assert!(c.enable_factory && !c.enable_vault && c.enable_farm);
        assert!(!c.enable_husbandry && c.enable_combat && c.packs.is_empty());
    }
    let d = PackFactory::builtin().config_for("base:overworld");
    let want = PackConfig::default();
    assert_eq!(d.enable_factory, want.enable_factory);
    assert_eq!(d.enable_combat, want.enable_combat);
}
