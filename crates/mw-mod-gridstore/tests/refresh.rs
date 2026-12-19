//! 增量快照必须与存读档重建的完整快照逐字段一致，且不改变世界摘要的推进结果。

use mw_mod_gridstore::{GridStoreModule, GridStoreSnapshot, GRIDSTORE_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build() -> World {
    let mut set = ModuleSet::new();
    set.add(GridStoreModule);
    set.build(WorldConfig {
        seed: 5,
        tick_ms: 50,
        threads: 1,
    })
    .unwrap()
}

fn full(w: &mut World) -> GridStoreSnapshot {
    let mut s = MemoryStore::default();
    w.save(&mut s).unwrap();
    let mut fresh = build();
    fresh.load(&mut s).unwrap();
    fresh.snapshot::<GridStoreSnapshot>().unwrap().1.clone()
}

#[test]
fn refresh_matches_full_snapshot_after_every_step() {
    let mut w = build();
    let steps: &[(&str, u64)] = &[
        ("cabinet_add 1 1", 50),
        ("cabinet_mode 1 100 0", 500),
        ("pumped_add 10 1000 10 bookkeep", 50),
        ("pumped_mode 10 90 0", 1000),
        ("line_add 1 2 2 1", 300),
        ("cabinet_mode 1 0 10", 1000),
        ("pumped_head 10 20", 50),
        ("pumped_mode 10 0 90", 1000),
        ("pumped_broken 10 1", 200),
        ("", 2000),
    ];
    for (i, (text, ms)) in steps.iter().enumerate() {
        if !text.is_empty() {
            let expected_revision = w.revision(GRIDSTORE_ID).unwrap();
            let _ = w.submit(RawCmd {
                player: 1,
                op: i as u64 + 1,
                expected_revision,
                target: GRIDSTORE_ID.into(),
                payload: text.as_bytes().to_vec(),
            });
        }
        w.advance(*ms).unwrap();
        let published = w.snapshot::<GridStoreSnapshot>().unwrap().1.clone();
        assert_eq!(published, full(&mut w), "第 {i} 步");
    }
}
