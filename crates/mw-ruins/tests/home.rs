//! 底座版遗迹：能走下去也能走上来，宝箱内容只由种子和坐标决定。

use mw_ruins::*;
use mw_worldgen::terrain::HeightSource;

struct Flat;
impl HeightSource for Flat {
    fn surface(&self, _: i64, _: i64, _: i64) -> i64 {
        70
    }
}

fn first_ruin(seed: i64) -> (RuinPlan, SeededRolls) {
    let cfg = RuinConfig::default();
    let a = ruin_anchors_in(&cfg, seed, &Flat, [-600, -600], [600, 600])[0];
    let r = SeededRolls { seed };
    let plan = plan_ruin(a, &r, a.x.div_euclid(cfg.cell), a.z.div_euclid(cfg.cell));
    (plan, r)
}

#[test]
fn every_layer_has_a_staircase_with_one_block_rises_and_headroom() {
    for seed in [1, 7, 2026] {
        let (p, r) = first_ruin(seed);
        let at = |x, y, z| home_block_at(&p, &r, x, y, z);
        let (s, ax, az) = (p.anchor.surface, p.anchor.x, p.anchor.z);
        for (top, floor) in [(0, 9), (9, 14), (14, 19), (19, 24)] {
            let mut last: Option<(i64, i64)> = None;
            for depth in (top + 1..floor).rev() {
                let y = s - depth;
                let steps: Vec<_> = (-9..=9)
                    .flat_map(|dx| (-9..=9).map(move |dz| (ax + dx, az + dz)))
                    .filter(|&(x, z)| at(x, y, z) == Some(RuinBlock::Stair))
                    .collect();
                assert_eq!(steps.len(), 1, "种子 {seed} 深度 {depth}");
                let (x, z) = steps[0];
                if let Some((px, pz)) = last {
                    assert_eq!((px - x).abs() + (pz - z).abs(), 1, "相邻两级挨着");
                }
                last = Some((x, z));
                // 踏面上方两格不能是实心（层板那一格由玩家挖开，地表以上是空气）。
                for up in 1..=2 {
                    let above = at(x, y + up, z);
                    assert!(
                        matches!(
                            above,
                            Some(RuinBlock::Air | RuinBlock::Door(_) | RuinBlock::Floor) | None
                        ),
                        "种子 {seed} 深度 {depth} 上方 {up}：{above:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn generated_chests_have_loot_and_deeper_layers_pay_more_iron() {
    let (p, r) = first_ruin(2026);
    let (s, ax, az) = (p.anchor.surface, p.anchor.x, p.anchor.z);
    let mut chests = vec![];
    for y in s - 24..s {
        for x in ax - 9..=ax + 9 {
            for z in az - 9..=az + 9 {
                if home_block_at(&p, &r, x, y, z) == Some(RuinBlock::Chest) {
                    chests.push([x, y, z]);
                }
            }
        }
    }
    assert_eq!(chests.len(), 8, "四层各两箱");
    for &pos in &chests {
        let loot = home_chest_loot(2026, &Flat, pos);
        assert!(!loot.is_empty());
        assert_eq!(loot, home_chest_loot(2026, &Flat, pos));
        if s - pos[1] > 19 {
            assert!(loot.iter().any(|l| l.item == "iron_ingot" && l.count >= 6));
        }
    }
    assert!(home_chest_loot(2026, &Flat, [ax, s + 10, az]).is_empty());
}
