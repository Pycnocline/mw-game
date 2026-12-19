//! 增量快照必须与存读档重建的完整快照逐字段一致，且不改变世界摘要的推进结果。

use mw_mod_research::{ResearchModule, ResearchSnapshot, RESEARCH_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build() -> World {
    let mut set = ModuleSet::new();
    set.add(ResearchModule);
    set.build(WorldConfig {
        seed: 5,
        tick_ms: 50,
        threads: 1,
    })
    .unwrap()
}

fn full(w: &mut World) -> ResearchSnapshot {
    let mut s = MemoryStore::default();
    w.save(&mut s).unwrap();
    let mut fresh = build();
    fresh.load(&mut s).unwrap();
    fresh.snapshot::<ResearchSnapshot>().unwrap().1.clone()
}

#[test]
fn refresh_matches_full_snapshot_after_every_step() {
    let mut w = build();
    let steps: &[(&str, u64)] = &[
        ("graph_load basic|Basic Craft|100|- |- |r_basic|0;adv|Advanced Tech|200|sample_a|basic|r_adv|2", 50),
        ("compute_set 100", 50),
        ("tier_set 1", 50),
        ("material_add sample_a 1", 50),
        ("enqueue 1 basic", 500),
        ("", 3000),
        ("tier_set 2", 50),
        ("enqueue 2 adv", 2000),
        ("", 5000),
    ];
    for (i, (text, ms)) in steps.iter().enumerate() {
        if !text.is_empty() {
            let expected_revision = w.revision(RESEARCH_ID).unwrap();
            let _ = w.submit(RawCmd {
                player: 1,
                op: i as u64 + 1,
                expected_revision,
                target: RESEARCH_ID.into(),
                payload: text.as_bytes().to_vec(),
            });
        }
        w.advance(*ms).unwrap();
        let published = w.snapshot::<ResearchSnapshot>().unwrap().1.clone();
        assert_eq!(published, full(&mut w), "第 {i} 步");
    }
}
