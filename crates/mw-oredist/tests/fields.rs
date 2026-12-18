use mw_fluidfield::{cycle, Field, FieldId, FieldMap};
use mw_oredist::{builtin_tables, names::*, permilles, vent_allowed, RegionFields};
use mw_worldgen::LatticeFields;

#[test]
fn percentages_and_surface_rules() {
    let tables = builtin_tables().unwrap();
    for (i, values, empty) in [(1, [307, 230, 153], 310), (2, [272, 272, 181], 275)] {
        let fluids = &tables[i].fluids;
        let rates = permilles(&fluids.weights, fluids.empty);
        assert_eq!(rates.iter().map(|r| r.1).collect::<Vec<_>>(), values);
        assert_eq!(1000 - rates.iter().map(|r| r.1).sum::<u32>(), empty);
    }
    for id in [GAS, WATER, "fluid_gas", "base:fluid_water"] {
        assert!(vent_allowed(id));
    }
    for id in [
        CRUDE,
        "fluid_crude",
        BRINE,
        GEOTHERMAL,
        NEAR,
        FAR,
        DEEP,
        "unknown",
    ] {
        assert!(!vent_allowed(id));
    }
    assert_eq!(canonical("base:fluid_crude"), CRUDE);
}

#[test]
fn home_identity_and_warped_windows() {
    let all = builtin_tables().unwrap();
    for seed in 1..=5 {
        for t in &all {
            let map = RegionFields::from_table(t, seed).unwrap();
            let fields = map.fields_in(-500, -500, 500, 500);
            assert!(fields.windows(2).all(|p| p[0].id < p[1].id));
            assert_eq!(fields.is_empty(), t.pass_level.is_none());
            let native = LatticeFields::new(seed);
            if t.region == "home" {
                assert_eq!(fields, native.fields_in(-500, -500, 500, 500));
            }
            for x in (-500..=500).step_by(17) {
                for z in (-500..=500).step_by(17) {
                    let f = map.field_at(x, z);
                    if t.region == "home" {
                        assert_eq!(f, native.field_at(x, z));
                    }
                    if t.pass_level.is_none() {
                        assert_eq!(f, None);
                    }
                    if let Some(f) = f {
                        assert_eq!(
                            fields
                                .binary_search_by_key(&f.id, |p| p.id)
                                .map(|i| &fields[i]),
                            Ok(&f)
                        );
                        assert!(map.fields_in(x, z, x, z).contains(&f));
                    }
                }
            }
            for f in fields {
                let rate = match f.fluid.as_str() {
                    CRUDE | GEOTHERMAL => 400..=1200,
                    GAS => 600..=1600,
                    WATER => 800..=2000,
                    BRINE => 500..=1400,
                    NEAR | FAR | DEEP => 200..=800,
                    _ => panic!("未知流体"),
                };
                assert!(rate.contains(&f.rate));
                assert_eq!(f.rate % 10, 0);
                assert_eq!(f.reserve % f.rate, 0);
                assert!((150..=600).contains(&(f.reserve / f.rate)));
            }
        }
    }
}

fn assert_sustained(f: &Field) {
    let mut reserve = f.reserve;
    for _ in 0..20000 {
        let next = cycle(f, reserve);
        assert!(next.out >= f.rate / 5);
        if next.sustained {
            assert_eq!(next.reserve, reserve);
        }
        reserve = next.reserve;
    }
    let next = cycle(f, reserve);
    assert!(next.sustained);
    assert_eq!(next.reserve, reserve);
}

#[test]
fn oil_never_depletes() {
    assert_sustained(&Field {
        id: FieldId { x: 0, z: 0 },
        fluid: CRUDE.into(),
        reserve: 10000,
        rate: 100,
    });
    for seed in 1..=5 {
        for t in builtin_tables()
            .unwrap()
            .iter()
            .filter(|t| matches!(t.region.as_str(), "home" | "far"))
        {
            let map = RegionFields::from_table(t, seed).unwrap();
            let oils: Vec<_> = map
                .fields_in(-300, -300, 300, 300)
                .into_iter()
                .filter(|f| f.fluid == CRUDE)
                .collect();
            assert!(!oils.is_empty());
            for f in oils {
                assert_sustained(&f);
            }
        }
    }
}
