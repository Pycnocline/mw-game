mod common;
use common::make;
use mw_world::{BlockPos, ChunkPos, ChunkSource};
use mw_worldgen::spawn::{candidates, Reject};
use mw_worldgen::{find_spawn, SpawnPreset};

fn count_in(
    seed: i64,
    cy: std::ops::RangeInclusive<i32>,
    pick: impl Fn(&mw_worldgen::Palette) -> Vec<mw_world::BlockId>,
) -> usize {
    let g = make(seed);
    let ids = pick(&g.palette);
    let mut n = 0;
    for cy in cy {
        for cz in -6..6 {
            for cx in -6..6 {
                let c = g.generate(ChunkPos::new(cx, cy, cz));
                n += c.iter().filter(|(_, b)| ids.contains(b)).count();
            }
        }
    }
    n
}

#[test]
fn surface_has_water_trees_and_layers() {
    assert!(count_in(5, 3..=4, |p| vec![p.water]) > 0);
    assert!(count_in(5, 3..=6, |p| vec![p.log]) > 0, "no trees");
    assert!(count_in(5, 3..=6, |p| vec![p.leaves]) > 0);
    assert!(count_in(5, 0..=0, |p| vec![p.bedrock]) > 0);
}

#[test]
fn caves_and_ores_underground() {
    let g = make(5);
    let mut air_underground = 0;
    for cz in -4..4 {
        for cx in -4..4 {
            for cy in 1..3 {
                let c = g.generate(ChunkPos::new(cx, cy, cz));
                air_underground += 4096 - c.non_air();
            }
        }
    }
    assert!(air_underground > 500, "no caves: {air_underground}");
    let ore = count_in(5, 1..=4, |p| p.ore.to_vec());
    let roots = count_in(5, 1..=4, |p| p.root.to_vec());
    assert!(ore > 100, "ore {ore}");
    assert!(roots > 0, "roots {roots}");
}

#[test]
fn dug_out_blocks_are_part_of_chunk_not_regenerated() {
    // 世界核心保存修改：同一区块再次生成得到未修改版本。
    let g = make(3);
    let pos = ChunkPos::new(0, 3, 0);
    let mut c = g.generate(pos);
    let original = c.clone();
    let p = BlockPos::new(1, 48, 1);
    c.set(p.local(), mw_world::AIR);
    assert_eq!(
        g.generate(pos).iter().collect::<Vec<_>>(),
        original.iter().collect::<Vec<_>>()
    );
}

#[test]
fn spawn_is_stable_across_threads_and_passes_checks() {
    let g = make(1234);
    let mut results = Vec::new();
    for t in [1, 3, 8] {
        let p = SpawnPreset {
            threads: t,
            ..SpawnPreset::default()
        };
        results.push(find_spawn(&g, &p));
    }
    assert!(results.windows(2).all(|w| w[0] == w[1]), "{results:?}");
    if let Ok(s) = &results[0] {
        assert!(s.index < 81);
        assert!(candidates(&SpawnPreset::default()).contains(&s.candidate));
        let ground = g.generate(BlockPos::new(s.x as i32, s.y as i32 - 1, s.z as i32).chunk());
        assert_ne!(
            ground.get(BlockPos::new(s.x as i32, s.y as i32 - 1, s.z as i32).local()),
            g.palette.air
        );
    }
}

#[test]
fn spawn_failure_reports_all_candidates_without_extending_search() {
    let g = make(1234);
    // 不可能的平地要求：全部候选失败，且只检查预设内的候选。
    let p = SpawnPreset {
        patch: 252,
        ..SpawnPreset::default()
    };
    let err = find_spawn(&g, &p).unwrap_err();
    assert_eq!(err.candidates, 81);
    assert_eq!(err.reasons.len(), 81);
    assert!(err.reasons.iter().all(|(_, r)| *r == Reject::NoFlatPatch));
}

#[test]
fn many_seeds_find_a_spawn() {
    let ok = (0..6)
        .filter(|s| find_spawn(&make(*s), &SpawnPreset::default()).is_ok())
        .count();
    assert!(ok >= 1, "no seed produced a valid spawn");
}
