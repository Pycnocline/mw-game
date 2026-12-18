use mw_logistics::belt::Line;
use mw_logistics::fluid::FluidLine;
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::tier::{Class, Heat, Material, PipeRules, Size, TierRules};
use mw_logistics::{Blocked, Stack};

const COPPER: Material = Material {
    class: Class::Metal,
    tier: 1,
};
const STEEL: Material = Material {
    class: Class::Metal,
    tier: 3,
};
const PLASTIC: Material = Material {
    class: Class::Polymer,
    tier: 2,
};

#[test]
fn item_pipe_service_time_follows_the_tier() {
    let ms = |m| TierRules.item_segment(m, Size::Standard).service_ms;
    assert_eq!([ms(COPPER), ms(STEEL), ms(PLASTIC)], [1_000, 500, 500]);
    assert_eq!(
        ms(Material {
            class: Class::Metal,
            tier: 4
        }),
        250
    );
    assert_eq!(TierRules.item_segment(STEEL, Size::Wide).packet, 8);
}

#[test]
fn five_steel_segments_deliver_the_first_packet_at_2500_ms() {
    let seg = TierRules.item_segment(STEEL, Size::Standard);
    let mut line = Line::new(vec![seg; 5]);
    let mut src = Chest::new(4, 64);
    src.give(Stack {
        item: 1,
        count: 100,
    });
    let mut dst = Chest::new(8, 64);
    line.advance(2_499, &mut src, &mut dst);
    assert_eq!(dst.total(), 0);
    line.advance(1, &mut src, &mut dst);
    assert_eq!(dst.total(), 4);
}

#[test]
fn fluid_rate_scales_with_tier_and_size_and_crystal_is_refused() {
    let rate = |m, s| TierRules.fluid_segment(m, s).unwrap().rate_ml_per_s;
    assert_eq!(
        [
            rate(COPPER, Size::Standard),
            rate(STEEL, Size::Standard),
            rate(PLASTIC, Size::Standard)
        ],
        [2_000, 4_000, 3_000]
    );
    assert_eq!(rate(STEEL, Size::Wide), 16_000);
    assert!(TierRules
        .fluid_segment(
            Material {
                class: Class::Crystal,
                tier: 2
            },
            Size::Standard
        )
        .is_none());
}

#[test]
fn heat_rating_and_hot_fluid_is_refused_without_harm() {
    let heat = |m| TierRules.heat_rating(m);
    assert_eq!(
        [heat(COPPER), heat(STEEL), heat(PLASTIC)],
        [Heat::Ambient, Heat::Warm, Heat::Ambient]
    );
    assert_eq!(
        heat(Material {
            class: Class::Metal,
            tier: 6
        }),
        Heat::Extreme
    );

    let mut line = FluidLine::new(vec![
        TierRules.fluid_segment(STEEL, Size::Standard).unwrap();
        2
    ]);
    line.rating = TierRules.heat_rating(STEEL);
    line.source_heat = Heat::Hot;
    let mut src = Tank::new(1_000);
    src.fill(1, 1_000).unwrap();
    let mut dst = Tank::new(1_000);
    line.advance(1_000, &mut src, &mut dst);
    assert_eq!(
        (src.amount(), line.in_transit(), dst.amount()),
        (1_000, 0, 0)
    );
    assert_eq!(line.blocked, Some(Blocked::TooHot));
    line.source_heat = Heat::Warm;
    line.advance(1_000, &mut src, &mut dst);
    assert!(dst.amount() > 0);
}
