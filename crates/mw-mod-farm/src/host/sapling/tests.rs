use super::*;
use crate::host::{use_kind, FarmHost, UseKind};

fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

#[test]
fn a_sapling_is_planted_on_soil_only() {
    let kind = use_kind("base:grass", Some("sapling_pine"));
    assert_eq!(kind, Some(UseKind::PlantSapling("base:sapling_pine")));
    assert_eq!(use_kind("base:stone", Some("sapling_pine")), None);
    assert_eq!(use_kind("base:grass", Some("sapling_maple")), None);
}

#[test]
fn growth_writes_trunk_and_leaves_and_waits_when_blocked() {
    let at = p(3, 10, -4);
    let air = |c: BlockPos| {
        Some(if c == at {
            "base:sapling_oak".to_owned()
        } else {
            "base:air".to_owned()
        })
    };
    let tree = grow_edits(7, at, "base:sapling_oak", &air).unwrap();
    assert!(tree.contains(&(at, "base:log")));
    assert!(tree.iter().filter(|e| e.1 == "base:log").count() >= 4);
    assert!(tree.iter().any(|e| e.1 == "base:leaves"));
    let cells: std::collections::BTreeSet<_> = tree.iter().map(|e| e.0).collect();
    assert_eq!(cells.len(), tree.len(), "同一格只写一次");

    let roofed = |c: BlockPos| {
        if c.y == at.y + 2 {
            Some("base:stone".to_owned())
        } else {
            air(c)
        }
    };
    assert_eq!(grow_edits(7, at, "base:sapling_oak", &roofed), None);
}

#[test]
fn due_saplings_wait_for_their_chunk_and_survive_a_save() {
    let mut host = FarmHost::new();
    host.plant_sapling(p(1, 2, 3), 1_000);
    assert!(!host.is_empty());
    let mut restored = FarmHost::new();
    restored.load(Some(&host.save())).unwrap();
    let mut saplings = restored.saplings.clone();
    assert!(saplings.take_due(SAPLING_GROW_MS, |_| true).is_empty());
    assert!(saplings
        .take_due(1_000 + SAPLING_GROW_MS, |_| false)
        .is_empty());
    let due = saplings.take_due(1_000 + SAPLING_GROW_MS, |_| true);
    assert_eq!(due, vec![p(1, 2, 3)]);
    assert!(saplings.0.is_empty());
}
