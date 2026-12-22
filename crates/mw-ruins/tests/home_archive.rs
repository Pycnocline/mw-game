//! 普通世界的档案柜与罗盘。期望由定义独立推出：近远深各取哪些距离、北是 z 减小。

use mw_ruins::*;
use mw_world::Registry;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::{Palette, WorldGen};

const SEED: i64 = 2026;

fn first_ruin() -> Anchor {
    let h = LayeredTerrain::default();
    ruin_anchors_in(&RuinConfig::default(), SEED, &h, [-700; 2], [700; 2])[0]
}

fn dist2(ruin: [i64; 2], p: [i64; 3]) -> i64 {
    (p[0] - ruin[0]).pow(2) + (p[2] - ruin[1]).pow(2)
}

#[test]
fn compass_names_the_side_the_ruin_is_on() {
    let h = LayeredTerrain::default();
    let a = first_ruin();
    // 两座遗迹至少相隔 48 格，偏开 20 格时最近的仍是这一座。
    let at = |dx, dz| home_compass(SEED, &h, [a.x + dx, a.z + dz]).map(|b| b.0);
    assert_eq!(at(-20, 0), Some(0), "遗迹在东");
    assert_eq!(at(0, 20), Some(2), "遗迹在北（z 更小）");
    assert_eq!(at(20, 0), Some(4), "遗迹在西");
    assert_eq!(at(0, -20), Some(6), "遗迹在南");
}

#[test]
fn archives_pick_near_far_and_deep_deposits() {
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let gen = WorldGen::standard(SEED, palette);
    let a = first_ruin();
    let ruin = [a.x, a.z];
    let ctx = gen.ctx();
    let mut all: Vec<i64> = ctx
        .deposits
        .anchors_in(
            ctx.seed,
            ctx.height,
            a.x - 1024,
            a.z - 1024,
            a.x + 1024,
            a.z + 1024,
        )
        .iter()
        .map(|d| dist2(ruin, [d.x, d.y, d.z]))
        .collect();
    all.sort_unstable();

    let near = home_archive_marks(&gen, ArchiveKind::Near, ruin);
    let got: Vec<_> = near.iter().map(|m| dist2(ruin, m.pos)).collect();
    assert_eq!(got, all[..3]);
    assert!(near.iter().all(|m| m.companions.is_empty()));

    let deep = home_archive_marks(&gen, ArchiveKind::Deep, ruin);
    assert_eq!(deep.len(), 1);
    assert_eq!(dist2(ruin, deep[0].pos), all[0]);
    assert!(!deep[0].companions.is_empty());

    let far = home_archive_marks(&gen, ArchiveKind::Far, ruin);
    assert_eq!(far.len(), 3);
    for m in far {
        let d = dist2(ruin, m.pos);
        assert!((1024 * 1024..=2048 * 2048).contains(&d), "{d}");
    }
}

#[test]
fn only_the_generated_cabinet_cell_is_an_archive() {
    let h = LayeredTerrain::default();
    let a = first_ruin();
    // 井口正上方不是柜位。
    assert_eq!(home_archive_at(SEED, &h, [a.x, a.surface + 1, a.z]), None);
    // 四层里第 1、3、4 层各一个柜子。
    let mut kinds = Vec::new();
    for y in a.surface - 24..a.surface {
        for x in a.x - 9..=a.x + 9 {
            for z in a.z - 9..=a.z + 9 {
                kinds.extend(home_archive_at(SEED, &h, [x, y, z]).map(|(_, k)| k));
            }
        }
    }
    assert_eq!(
        kinds,
        [ArchiveKind::Deep, ArchiveKind::Far, ArchiveKind::Near]
    );
}
