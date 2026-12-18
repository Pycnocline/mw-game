use mw_oredist::*;
use mw_worldgen::{
    ores::{DepositSource, ScatteredDeposits},
    palette::BlockId,
    terrain::{HeightSource, LayeredTerrain},
    Palette,
};

#[test]
fn table_invariants_and_cross_region_diagnostics() {
    let all = builtin_tables().unwrap();
    assert_eq!(all.len(), 6);
    assert!(validate_tables(&all).is_empty());
    let check = |t: &[RegionTable], msg: &str| {
        assert!(validate_tables(t).iter().any(|err| err.contains(msg)))
    };
    let mut t = all.clone();
    t[1].kinds.remove(0);
    check(&t, "近外域没有含铁类或铜类通用金属的矿床");
    let mut t = all.clone();
    t[2].specialty.push("ore_titanium".into());
    check(&t, "特产 ore_titanium 出现在多个区域");
    let mut t = all.clone();
    t[2].kinds[1].companions.push(("ore_titanium".into(), 1));
    check(&t, "特产 ore_titanium 出现在多个区域");
    let mut t = all.clone();
    for k in &mut t[0].kinds {
        k.weight = 0;
    }
    check(&t, "本土矿床权重总和为 0");
    let mut t = all.clone();
    t[3].kinds[1].root = 5;
    check(&t, "重复使用矿根 5");
    let mut t = all.clone();
    t[3].kinds[1].root = 11;
    check(&t, "重复使用矿根 11");
    let mut t = all.clone();
    t[2].fluids.weights.push(("fluid_crude".into(), 1));
    check(&t, "重复登记");
    assert!(parse_table("{}").is_err());
    let bad = include_str!("../data/regions/home.json").replace("\"radius\": 6", "\"radius\": 20");
    assert!(parse_table(&bad).is_err());
    assert!(RegionDeposits::from_table(&all[0], &|_| None, 96, 16, 65).is_err());
    assert!(RegionDeposits::from_table(&all[0], &|_| Some(BlockId(1)), 32, 16, 65).is_err());
}

#[test]
fn native_five_kinds_retained_in_new_preset() {
    let palette = Palette::register(&mut Default::default()).unwrap();
    let old = ScatteredDeposits::native_default(&palette);
    let t = &builtin_tables().unwrap()[0];
    let resolve = |id: &str| {
        if let Some(root) = id.strip_prefix("ore_root_") {
            return palette.root.get(root.parse::<usize>().ok()?).copied();
        }
        let index = mw_worldgen::palette::ORE_NAMES
            .iter()
            .position(|&n| Some(n) == id.strip_prefix("ore_"));
        Some(index.map_or(BlockId(900), |i| palette.ore[i]))
    };
    let new = RegionDeposits::from_table(t, &resolve, 96, 16, 65).unwrap();
    assert_eq!(new.kinds().len(), 9);
    for (a, b) in old.kinds.iter().zip(new.kinds()) {
        assert_eq!(
            (a.weight, a.y_min, a.y_max, a.radius),
            (b.weight, b.y_min, b.y_max, b.radius)
        );
        assert_eq!(
            (a.main, &a.companions, a.trace, a.root),
            (b.main, &b.companions, b.trace, b.root)
        );
    }
}

#[test]
fn depths_spacing_windows_and_region_salts() {
    let tables = builtin_tables().unwrap();
    let terrain = LayeredTerrain::default();
    for seed in 1..=10 {
        let mut locations = vec![];
        for t in &tables {
            let src = RegionDeposits::from_table(t, &|_| Some(BlockId(23)), 96, 16, 65).unwrap();
            let all = src.anchors_in(seed, &terrain, -600, -600, 600, 600);
            assert_eq!(all, src.anchors_in(seed, &terrain, -600, -600, 600, 600));
            assert_eq!(
                src.anchors_in(seed, &terrain, -120, -120, 120, 120),
                all.iter()
                    .copied()
                    .filter(|p| p.x.abs() <= 120 && p.z.abs() <= 120)
                    .collect::<Vec<_>>()
            );
            for (i, p) in all.iter().enumerate() {
                let k = &src.kinds()[p.kind];
                assert!((k.y_min..=k.y_max).contains(&p.y));
                assert!(p.y <= terrain.surface(seed, p.x, p.z) - 4);
                for q in &all[i + 1..] {
                    assert!((q.x - p.x).pow(2) + (q.z - p.z).pow(2) >= 32 * 32 - 1);
                }
            }
            assert_eq!(all.is_empty(), t.pass_level.is_none());
            if !all.is_empty() {
                let pos: Vec<_> = all.iter().map(|p| (p.x, p.z)).collect();
                assert!(!locations.contains(&pos));
                locations.push(pos);
            }
        }
    }
}
