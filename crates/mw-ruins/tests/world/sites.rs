use crate::*;

#[test]
fn minimum_spacing() {
    for seed in 1..=20 {
        let r = SeededRolls { seed };
        let ruin = |x, z| anchor_in_cell(&RuinConfig::default(), &r, &Flat(70), seed, x, z);
        let isle = |x, z| island_in_cell(&IslandConfig::default(), &r, x, z);
        for x in -8..=8 {
            for z in -8..=8 {
                for (nx, nz) in [(x + 1, z), (x, z + 1), (x + 1, z + 1), (x + 1, z - 1)] {
                    if let (Some(a), Some(b)) = (ruin(x, z), ruin(nx, nz)) {
                        assert!(a.x.abs_diff(b.x).max(a.z.abs_diff(b.z)) >= 49);
                    }
                    if let (Some(a), Some(b)) = (isle(x, z), isle(nx, nz)) {
                        let dist = a.center[0]
                            .abs_diff(b.center[0])
                            .max(a.center[2].abs_diff(b.center[2]));
                        assert!(dist >= 49 && dist >= 9 + (a.radius + b.radius) as u64);
                    }
                }
            }
        }
    }
}

fn sample_island() -> IslandPlan {
    island_in_cell(&IslandConfig::default(), &FixedRolls(7), 0, 0).unwrap()
}

#[test]
fn island_dimensions() {
    let p = sample_island();
    assert_eq!(p.center, [31, 87, 31]);
    assert_eq!((p.radius, p.thickness, p.theme), (15, 7, Theme::Slag));
    assert_eq!(
        island_in_cell(&IslandConfig::default(), &FixedRolls(6000), 0, 0),
        None
    );
    let cfg = IslandConfig {
        r_max: 8,
        ..Default::default()
    };
    assert_eq!(
        island_in_cell(&cfg, &FixedRolls(7), 0, 0)
            .unwrap()
            .thickness,
        4
    );
    assert!(island_in_cell(&IslandConfig { margin: 7, ..cfg }, &FixedRolls(7), 0, 0).is_none());
}

#[test]
fn island_profile_and_keepout() {
    let p = sample_island();
    let [cx, cy, cz] = p.center;
    let mut count = [0; 3];
    for dx in -16..=16 {
        for dz in -16..=16 {
            let d2 = dx * dx + dz * dz;
            for dy in -8..=2 {
                let (x, y, z) = (cx + dx, cy + dy, cz + dz);
                let b = island_block_at(&p, &FixedRolls(7), x, y, z);
                assert_eq!(
                    core_keepout(&p, x, y, z),
                    dx.abs().max(dz.abs()).max(dy.abs()) <= 4
                );
                if dy <= 0 {
                    assert_eq!(b.is_some(), d2 <= 225 && -dy <= 7 * (225 - d2) / 225);
                }
                match b {
                    Some(IslandBlock::Core) => {
                        assert_eq!([x, y, z], p.center);
                        count[0] += 1;
                    }
                    Some(IslandBlock::Cluster) => {
                        assert_eq!(dy, 1);
                        assert!(d2 >= 4);
                        count[1] += 1;
                    }
                    Some(IslandBlock::Specialty) => {
                        assert_eq!(dy, 1);
                        assert!((1..=225).contains(&d2));
                        count[2] += 1;
                    }
                    _ => assert!(dy <= 0 || b.is_none()),
                }
            }
        }
    }
    assert_eq!(count, [1, 1, 3]);
}

#[test]
fn deterministic_seed_and_rates() {
    let sample = |seed| {
        let r = SeededRolls { seed };
        let p = plan_ruin(sample().anchor, &r, 0, 0);
        let loot = chest_loot(&p, &r, 4, 1, &LootCfg::default());
        let island = island_in_cell(
            &IslandConfig {
                present: 10000,
                ..Default::default()
            },
            &r,
            0,
            0,
        );
        (p, loot, island)
    };
    assert_eq!(sample(1), sample(1));
    assert_ne!(sample(1), sample(2));
    let r = SeededRolls { seed: 1 };
    let (mut ruins, mut islands) = (0, 0);
    for x in -10..10 {
        for z in -10..10 {
            ruins +=
                i32::from(anchor_in_cell(&RuinConfig::default(), &r, &Flat(70), 1, x, z).is_some());
            islands += i32::from(island_in_cell(&IslandConfig::default(), &r, x, z).is_some());
        }
    }
    assert!((100..=140).contains(&ruins), "{ruins}");
    assert!((220..=260).contains(&islands), "{islands}");
}
