//! 流体田分布：确定性、数值范围、边界不规整、勘测与查询一致。

use mw_fluidfield::{Field, FieldMap};
use mw_worldgen::fluids::CELL;
use mw_worldgen::LatticeFields;

#[test]
fn same_seed_same_fields_and_seeds_differ() {
    let (a, b, c) = (
        LatticeFields::new(42),
        LatticeFields::new(42),
        LatticeFields::new(43),
    );
    let probe = |m: &LatticeFields| {
        (-20..20)
            .map(|i| m.field_at(i * 37, i * -53))
            .collect::<Vec<_>>()
    };
    assert_eq!(probe(&a), probe(&b));
    assert_ne!(probe(&a), probe(&c));
}

#[test]
fn values_stay_in_documented_ranges() {
    let m = LatticeFields::new(7);
    let fields = m.fields_in(-4000, -4000, 4000, 4000);
    assert!(fields.len() > 100);
    for f in &fields {
        assert!(f.reserve >= f.rate && f.rate >= 5, "{f:?}");
        let depth = f.reserve / f.rate;
        assert!((150..=600).contains(&depth), "{f:?}");
        assert!(["crude_oil", "light_gas", "water"].contains(&f.fluid.as_str()));
    }
    let share =
        |name: &str| fields.iter().filter(|f| f.fluid == name).count() as f64 / fields.len() as f64;
    // 非空田里 250:120:80 的比例，容许抽样波动。
    assert!((share("crude_oil") - 0.555).abs() < 0.1);
    assert!((share("light_gas") - 0.267).abs() < 0.1);
}

#[test]
fn about_forty_five_percent_of_cells_are_filled() {
    let m = LatticeFields::new(11);
    let (mut filled, mut total) = (0, 0);
    for cx in -60..60 {
        for cz in -60..60 {
            total += 1;
            filled += m
                .field_at(cx * CELL + CELL / 2, cz * CELL + CELL / 2)
                .is_some() as i32;
        }
    }
    let p = f64::from(filled) / f64::from(total);
    assert!((0.38..0.52).contains(&p), "{p}");
}

#[test]
fn survey_lists_ascending_without_duplicates_and_covers_queries() {
    let m = LatticeFields::new(5);
    let list = m.fields_in(-500, -300, 700, 900);
    assert!(list.windows(2).all(|w| w[0].id < w[1].id));
    for i in 0..400 {
        let (x, z) = (-500 + i * 3, -300 + i * 5 % 1200);
        let (x, z) = (x.clamp(-500, 700), z.clamp(-300, 900));
        if let Some(f) = m.field_at(x, z) {
            assert!(list.contains(&f), "({x},{z}) {f:?}");
        }
    }
}

#[test]
fn boundaries_are_warped_but_bounded() {
    let m = LatticeFields::new(3);
    // 沿 x 方向扫一条线，记下田变化的位置；规整网格时它们都落在 48 的倍数上。
    let mut cuts = Vec::new();
    let mut last: Option<Option<Field>> = None;
    for x in -2000..2000 {
        let cur = m.field_at(x, 100);
        if last
            .as_ref()
            .is_some_and(|l| l.as_ref().map(|f| f.id) != cur.as_ref().map(|f| f.id))
        {
            cuts.push(x);
        }
        last = Some(cur);
    }
    assert!(cuts.len() > 20);
    assert!(cuts.iter().any(|x| x.rem_euclid(CELL) != 0));
    // 田格编号与规整网格的差不超过 1：偏移被限制在 WARP 以内。
    for x in (-2000..2000).step_by(7) {
        for z in (-2000..2000).step_by(61) {
            if let Some(f) = m.field_at(x, z) {
                assert!((f.id.x - x.div_euclid(CELL)).abs() <= 1, "({x},{z})");
                assert!((f.id.z - z.div_euclid(CELL)).abs() <= 1, "({x},{z})");
            }
        }
    }
}
