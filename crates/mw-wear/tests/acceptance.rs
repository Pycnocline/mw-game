use mw_wear::*;
use BagTier::*;

fn roundtrip<T: WearState + Eq + std::fmt::Debug>(state: &T) {
    let bytes = state.encode();
    assert_eq!(&T::decode(&bytes).unwrap(), state);
    assert!(T::decode(&bytes[..bytes.len() - 1]).is_err());
}
#[test]
fn tiers_filter_and_overflow() {
    assert_eq!([Cloth, Leather, Reinforced].map(bag_slots), [9, 18, 36]);
    let mut b = Bag::new(Cloth);
    b.slots.fill(Some(("ore".into(), 1)));
    let old = b.slots.clone();
    b.upgrade(Leather).unwrap();
    assert_eq!(&b.slots[..9], &old);
    assert_eq!(b.slots.len(), 18);
    assert!(matches!(b.upgrade(Cloth), Err(WearError::NotAllowed(_))));
    assert!(upgrade(Leather, Cloth, 20).is_err());
    assert!(!can_nest(true));
    assert!(can_nest(false));
    b.slots[9..16].fill(Some(("rock".into(), 7)));
    let ids: Vec<_> = (0..10).map(|n| format!("metal{n}")).collect();
    b.set_filter(&ids[..9]).unwrap();
    assert_eq!(b.set_filter(&ids), Err(WearError::TooMany));
    assert_eq!(b.absorb("metal0", 200, 64), (128, 72));
    assert_eq!(b.absorb("ore", 10, 64), (0, 10));
    roundtrip(&b);
    b.slots.pop();
    assert!(Bag::decode(&b.encode()).is_err());
}
#[test]
fn tanks_owner_and_crafting() {
    let mut e = Expedition::new(10);
    assert_eq!(e.slots.len(), 24);
    assert_eq!(e.fill(0, Liquid::Fuel, 8000), Ok(8000));
    assert_eq!(e.fill(0, Liquid::Fuel, 1000), Ok(0));
    e.fill(1, Liquid::Water, 600).unwrap();
    assert_eq!(
        e.fill(1, Liquid::Fuel, 1),
        Err(WearError::NotAllowed("一罐一种液体"))
    );
    assert!(e.refuel(1).is_err());
    roundtrip(&e);
    for _ in 0..8 {
        assert_eq!(e.refuel(0), Ok(1000))
    }
    assert_eq!(e.refuel(0), Err(WearError::Empty("燃油不足")));
    assert_eq!(e.fill(0, Liquid::Coolant, u32::MAX), Ok(8000));
    assert_eq!(e.tank(1), Some((Liquid::Water, 600)));
    assert!(e.can_open(10));
    assert!(!e.can_open(7));
    assert!(Expedition::hand_craft_only(false));
    assert!(!Expedition::hand_craft_only(true));
}
#[test]
fn majority_and_roll() {
    let mut players: [_; 4] = std::array::from_fn(|i| Sleeper {
        id: i as u64,
        afk: i == 3,
        in_bed: i != 2,
    });
    assert!(majority_asleep(&players));
    players[0].in_bed = false;
    assert!(!majority_asleep(&players));
    assert!(!majority_asleep(&players[3..]));
    assert!(Roll::unfold().wake(true).placed_on_ground);
    assert!(!Roll::unfold().wake(false).placed_on_ground);
    roundtrip(&players[1]);
    roundtrip(&wake_return(true));
}
#[test]
fn single_shared_skip() {
    let skip = skip_to_morning(900000, 1200000, 300000);
    assert_eq!(skip, 600000);
    assert_eq!(skip_to_morning(100000, 1200000, 300000), 200000);
    assert_eq!(skip_to_morning(1500000, 1200000, 300000), 0);
    let deliveries = |dt: u64| {
        let mut at = 900000;
        let mut count = 0;
        while at < 900000 + skip {
            let next = at + dt;
            if at < 930000 && 930000 <= next {
                count += 1;
            }
            at = next;
        }
        (at, count)
    };
    assert_eq!(deliveries(skip), (1500000, 1));
    assert_eq!(deliveries(1), deliveries(skip));
}
#[test]
fn darkness_and_display() {
    use Darkness::*;
    assert_eq!(set_darkness(Standard, Dim), Ok(Dim));
    assert_eq!(set_darkness(Dim, Standard), Err(WearError::OnlyLower));
    for (d, outdoors, caves) in [(Standard, 4, 2), (Dim, 2, 0), (Black, 0, 0)] {
        assert_eq!(min_ambient(d), Ambient { outdoors, caves });
        roundtrip(&d)
    }
    assert!(!hostile_may_spawn(0, 4));
    assert!(hostile_may_spawn(0, 2));
    assert_eq!([1, 11, 10, 20].map(|d| light_at(14, d)), [13, 3, 4, 0]);
    assert!(hostile_may_spawn(3, 0));
    assert!(!hostile_may_spawn(4, 0));
    assert_eq!([2, 12].map(|v| display_light(v, true)), [8, 12]);
}
#[test]
fn light_footprint_and_power() {
    assert_eq!(
        [1, 2].map(|tier| energy_for_ms(tier, 3600000)),
        [3600, 18000]
    );
    let origin = Cell { x: 0, y: 0, z: 0 };
    let mut lamp = Lamp { tier: 2, on: true };
    for dir in [
        Dir::East,
        Dir::West,
        Dir::Up,
        Dir::Down,
        Dir::South,
        Dir::North,
    ] {
        let points = beam_cells(origin, dir, 32);
        assert_eq!(points.len(), 288);
        assert_eq!(points[4], (origin, 15));
        assert_eq!(points[14 * 9].1, 1);
        assert_eq!(points[15 * 9].1, 0);
        assert_eq!(lamp.lit_cells(origin, dir), &points[..135]);
    }
    roundtrip(&lamp);
    lamp.on = false;
    assert!(lamp.lit_cells(origin, Dir::Up).is_empty());
    lamp = Lamp { tier: 1, on: true };
    assert_eq!(lamp.lit_cells(origin, Dir::Up), vec![(origin, 15)]);
}
#[test]
fn seeded_conservation_and_monotonicity() {
    let mut seed = 441u32;
    let mut bag = Bag::new(Cloth);
    bag.set_filter(&["ore".into()]).unwrap();
    for i in 0..1000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let qty = seed % 7;
        let before = bag.slots.clone();
        if i == 100 || i == 200 {
            bag.upgrade(if i == 100 { Leather } else { Reinforced })
                .unwrap();
            assert_eq!(&bag.slots[..before.len()], &before)
        }
        let total = |b: &Bag| b.slots.iter().flatten().map(|(_, n)| n).sum::<u32>();
        let old = total(&bag);
        let (added, left) = bag.absorb("ore", qty, 64);
        assert_eq!(added + left, qty);
        assert_eq!(total(&bag), old + added);
        if i % 17 == 0 {
            roundtrip(&bag)
        }
    }
    for x in 0..16 {
        for y in 0..16 {
            let d = u32::from(y);
            assert!(light_at(x, d) >= light_at(x, d + 1));
            if !hostile_may_spawn(x, y) {
                assert!(!hostile_may_spawn(x + 1, y));
                assert!(!hostile_may_spawn(x, y + 1))
            }
        }
    }
}
