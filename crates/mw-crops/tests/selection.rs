mod common;
use common::*;
use mw_crops::*;
use mw_genome::{Climate, Dec, Enc, SeqRoller, SiteView};

struct Site;
impl SiteView for Site {
    fn climate(&self) -> Climate {
        TEMPERATE
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "hills"
    }
}
#[test]
fn crossing_orders_neighbors_and_consumes_only_required_rolls() {
    let mut t = table();
    let a = Mature {
        pos_id: 10,
        crop: 0,
        traits: Traits {
            growth: 6,
            fruit: 2,
            resist: 3,
        },
    };
    let b = Mature {
        pos_id: 11,
        crop: 1,
        traits: Traits {
            growth: 9,
            fruit: 4,
            resist: 3,
        },
    };
    let c = Mature {
        pos_id: 12,
        crop: 0,
        traits: Traits {
            growth: 4,
            ..a.traits
        },
    };
    assert_eq!(
        [1, 2, 3, 4, 5].map(cross_chance),
        [0, 1000, 1500, 2000, 2000]
    );
    let mut r = SeqRoller::new(&[1500]);
    assert_eq!(try_cross(&t, &[a], &Site, &mut r), None);
    assert_eq!(r.left(), 1);
    assert_eq!(try_cross(&t, &[a, b, c], &Site, &mut r), None);
    let expected = Traits {
        growth: 8,
        fruit: 2,
        resist: 3,
    };
    for (seq, crop) in [
        (
            vec![1499, 0, 0, 799, 8000, 1000, 5000],
            t.index("emmer").unwrap(),
        ),
        (vec![1499, 0, 0, 800, 5000, 8000, 1000, 5000], 1),
        (vec![1499, 0, 0, 4999, 8000, 1000, 5000], 0),
    ] {
        if crop == 0 {
            t.mutations.rules.clear();
        }
        let mut r = SeqRoller::new(&seq);
        assert_eq!(
            try_cross(&t, &[c, b, a], &Site, &mut r),
            Some(Offspring {
                crop,
                traits: expected
            })
        );
        assert_eq!(r.left(), 0);
    }
    assert_eq!(SEED.growth, expected.growth);
}

#[test]
fn coverage_and_region_filters_use_declared_windows() {
    let mut t = table();
    t.defs.truncate(13);
    assert_eq!(
        t.band_coverage(11),
        Err(vec![(0, 4), (1, 8), (2, 10), (3, 9), (4, 5)])
    );
    assert_eq!(t.band_coverage(2), Ok(()));
    assert_eq!(t.for_climate(TEMPERATE), [0, 1, 3, 4, 6, 7, 8, 9, 12]);
    t.defs
        .retain(|d| !matches!(d.id.as_str(), "rye" | "carrot" | "potato"));
    assert_eq!(t.band_coverage(2), Err(vec![(0, 1)]));
    let fixture = include_str!("fixtures/crops.json");
    assert!(CropTable::from_json(&fixture.replace("\"wheat\"", "\"rye\"")).is_err());
    assert!(CropTable::from_json(&fixture.replace("60000", "0")).is_err());
    assert!(CropTable::from_json(
        &fixture.replace("\"result\": \"emmer\"", "\"result\": \"absent\"")
    )
    .is_err());
}

#[test]
fn garden_boundaries_and_one_pending_regeneration() {
    let crops = [0, 4, 12];
    assert_eq!(
        garden_draw(&crops, &mut SeqRoller::new(&[100, 5000, 9000])),
        crops
    );
    assert_eq!(
        garden_draw(&crops, &mut SeqRoller::new(&[3333, 3334, 6666])),
        [0, 4, 4]
    );
    assert_eq!(
        garden_draw(&crops, &mut SeqRoller::new(&[6667, 9999, 0])),
        [12, 12, 0]
    );
    let t = table();
    let berry = WildDef {
        id: "berry".into(),
        window: t.defs[12].window,
        regen_ms: 600000,
        amount: 3,
    };
    let mut spot = RegenSpot::default();
    assert_eq!(spot.harvest(&berry, 0), Ok(3));
    assert_eq!(spot.harvest(&berry, 599000), Err(1000));
    let mut e = Enc::new();
    spot.encode(&mut e);
    let bytes = e.finish();
    let mut spot = RegenSpot::decode(&mut Dec::new(&bytes)).unwrap();
    spot.encode(&mut e);
    assert_eq!(e.finish(), bytes);
    assert_eq!(spot.harvest(&berry, 600000), Ok(3));
    assert_eq!(spot.harvest(&berry, 700000), Err(500000));
    assert_eq!(spot.harvest(&berry, 9_000_000), Ok(3));
    let plants = [
        berry,
        WildDef {
            id: "resin".into(),
            window: t.defs[2].window,
            regen_ms: 1200000,
            amount: 60,
        },
    ];
    assert_eq!(region_plants(&plants, TEMPERATE), [0]);
    assert_eq!(
        check_starts(&plants, &[TEMPERATE], &[&["berry", "fiber"], &["resin"]]),
        Err(vec!["resin".into()])
    );
    assert!(check_starts(&plants, &[TEMPERATE.shifted(1, 1)], &[&["wax", "resin"]]).is_ok());
}
