use super::*;
use crate::host::{use_kind, FarmHost, UseKind};
use mw_world::{coord, BlockId, Chunk, ChunkPos};

fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

struct OpenGrid(Option<ChunkPos>);

impl Grid for OpenGrid {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        static EMPTY: std::sync::OnceLock<Chunk> = std::sync::OnceLock::new();
        (self.0 == Some(pos)).then(|| EMPTY.get_or_init(Chunk::default))
    }
    fn is_water(&self, _block: BlockId) -> bool {
        false
    }
}

#[test]
fn a_sapling_is_planted_on_soil_only() {
    let kind = use_kind("base:grass", Some("sapling_pine"));
    assert_eq!(kind, Some(UseKind::PlantSapling("base:sapling_pine")));
    assert_eq!(use_kind("base:stone", Some("sapling_pine")), None);
    assert_eq!(use_kind("base:grass", Some("sapling_maple")), None);
    assert_eq!(
        use_kind("base:sapling_oak", Some("compost")),
        Some(UseKind::FeedSapling)
    );
    assert_eq!(use_kind("base:sapling_maple", Some("compost")), None);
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
fn varied_growth_is_deterministic_and_responds_to_salt() {
    let at = p(4, 10, 4);
    let air = |c: BlockPos| {
        Some(if c == at {
            "base:sapling_oak".to_owned()
        } else {
            "base:air".to_owned()
        })
    };
    let a = grow_edits_varied(42, 1_000, at, "base:sapling_oak", &air).unwrap();
    let b = grow_edits_varied(42, 1_000, at, "base:sapling_oak", &air).unwrap();
    assert_eq!(a, b);
    let mut saw_diff = false;
    for salt in 1..20u64 {
        if grow_edits_varied(42, salt * 1000, at, "base:sapling_oak", &air) != Some(a.clone()) {
            saw_diff = true;
            break;
        }
    }
    assert!(saw_diff, "不同 salt 应产生可区分的树形");
}

#[test]
fn due_saplings_wait_for_their_chunk_and_survive_a_save() {
    let at = p(1, 2, 3);
    let mut host = FarmHost::new();
    host.plant_sapling_seeded(at, 1_000, 7);
    assert!(!host.is_empty());
    let mut restored = FarmHost::new();
    restored.load(Some(&host.save())).unwrap();
    let mut saplings = restored.saplings.clone();
    let max_due = 1_000 + SAPLING_GROW_MS * 130 / 100 + 10;
    assert!(saplings
        .step_all(1_000, 7, &OpenGrid(Some(at.chunk())), |_| false)
        .is_empty());
    assert!(saplings
        .step_all(max_due, 7, &OpenGrid(None), |_| false)
        .is_empty());
    let due = saplings.step_all(max_due, 7, &OpenGrid(Some(at.chunk())), |_| false);
    assert_eq!(due, vec![(at, 1_000)]);
    assert!(saplings.0.is_empty());
}
