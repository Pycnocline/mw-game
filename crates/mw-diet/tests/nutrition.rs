use mw_diet::*;

#[test]
fn four_categories_are_distinct_and_only_gain_buffs() {
    use Category::*;
    let mut n = Nutrients::new();
    n.eat(6, &[Produce, MeatEgg, Produce, PlantProtein]);
    n.eat(4, &[Grain]);
    assert_eq!(n.vals, [40, 30, 30, 0]);
    n.eat(100, &[PlantProtein]);
    assert_eq!(n.vals, [40, 30, 30, 0]);
    n.vals[1] = 90;
    for _ in 0..2 {
        n.eat(3, &[Produce]);
        assert_eq!(n.vals[1], 100);
    }
    n.vals = [50, 70, 55, 80];
    assert_eq!(n.active().len(), 5);
    assert_eq!(
        nutrient_buffs(&n),
        Buffs {
            move_speed: 5,
            regen: 10,
            melee: 10,
            fall_damage: -20,
            craft: 5,
            mine: 0
        }
    );
    n.vals[0] = 49;
    assert_eq!(n.active().len(), 3);
    assert_eq!(nutrient_buffs(&n).move_speed, 0);
    assert_eq!(nutrient_buffs(&n).craft, 0);
}

#[test]
fn in_world_time_decays_from_partial_intervals() {
    let mut n = Nutrients::new();
    n.vals[0] = 60;
    let mut bulk = n.clone();
    n.tick(1_200_000);
    assert_eq!(n.active(), ["base:buff_nutrient_grain"]);
    n.tick(60_000);
    assert_eq!(n.vals[0], 50);
    n = Nutrients::decode(&n.encode()).unwrap();
    n.tick(60_000);
    assert_eq!(n.vals[0], 49);
    assert!(n.active().is_empty());
    bulk.tick(1_320_000);
    assert_eq!(bulk, n);
    n.tick(u64::MAX);
    assert_eq!(n.vals, [0; 4]);
}

#[test]
fn variety_and_merged_caps_include_eviction_in_previews() {
    let mut v = Variety::default();
    for key in ["浆果饮", "烤饼", "浆果饮", "煎蛋", "胡萝卜炖肉", "烤饼"] {
        v.eat(key);
    }
    assert_eq!((v.distinct(), v.tier()), (4, 1));
    for key in ["酱", "A", "B", "C", "D", "E", "F", "G", "H", "I", "A", "B"] {
        v.eat(key);
    }
    assert_eq!(v.preview("A"), (9, 2));
    assert_eq!((v.distinct(), v.tier()), (10, 3));
    let mut n = Nutrients::new();
    n.vals = [50; 4];
    let all = combine(
        &DietRules {
            nutrients: true,
            variety: true,
        },
        &n,
        &v,
    );
    assert_eq!((all.regen, all.craft, all.mine), (30, 15, 10));
    let only = combine(
        &DietRules {
            nutrients: false,
            variety: true,
        },
        &n,
        &v,
    );
    assert_eq!(only, variety_buffs(3));
    let doubled = only.merged(only);
    assert_eq!((doubled.regen, doubled.craft, doubled.mine), (30, 15, 15));
    v.eat("A");
    assert_eq!((v.distinct(), v.tier()), (9, 2));
    for _ in 0..12 {
        v.eat("B");
    }
    assert_eq!((v.distinct(), v.tier()), (1, 0));
}

#[test]
fn presets_and_hunger_boundaries() {
    use HungerStatus::*;
    use Intensity::*;
    assert!(Strict.can_change_to(Standard));
    assert!(!Standard.can_change_to(Strict));
    assert!(!Relaxed.can_change_to(Standard));
    for (intensity, pace) in [(Relaxed, 100), (Standard, 100), (Strict, 150)] {
        let p = intensity.preset();
        assert_eq!((p.crop_stage_percent, p.pen_cycle_percent), (pace, pace));
        let mut h = Hunger::new(&p);
        if intensity == Relaxed {
            assert_eq!(h.status(&p), None);
            assert_eq!(h.zero_effect(&p), ZeroEffect::None);
            continue;
        }
        assert_eq!(h.bar, 20);
        let duration = if intensity == Standard {
            4800000
        } else {
            2400000
        };
        h.tick(&p, duration);
        assert_eq!(
            h.zero_effect(&p),
            if intensity == Standard {
                ZeroEffect::NoRegen
            } else {
                ZeroEffect::NoRegenNoSprint
            }
        );
        h.eat(&p, 6);
        assert_eq!(h.bar, 6);
        assert_eq!(h.zero_effect(&p), ZeroEffect::None);
        for (bar, expected) in [
            (15, Full),
            (14, Slight),
            (10, Slight),
            (9, Hungry),
            (5, Hungry),
            (4, VeryHungry),
            (0, Empty),
        ] {
            h.bar = bar;
            assert_eq!(h.status(&p), Some(expected));
        }
    }
}

#[test]
fn randomized_meals_and_sliced_time_round_trip() {
    let p = Intensity::Strict.preset();
    let mut h = Hunger::new(&p);
    let mut n = Nutrients::new();
    let mut v = Variety::default();
    let mut seed = 91u64;
    for _ in 0..1000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let dt = seed % 500000;
        let sat = effective_satiety((seed % 12) as u32, &p);
        h.eat(&p, sat);
        n.eat(sat, &[NUTRIENT_CATS[(seed % 4) as usize]]);
        v.eat(&format!("dish-{}", seed % 16));
        let mut x = h;
        let mut y = n.clone();
        h.tick(&p, dt);
        n.tick(dt);
        for part in [dt / 3, dt - dt / 3] {
            x.tick(&p, part);
            y.tick(part);
        }
        assert_eq!((h, &n), (x, &y));
        assert_eq!(Hunger::decode(&h.encode()), Ok(h));
        assert_eq!(Nutrients::decode(&n.encode()).unwrap(), n);
        assert_eq!(Variety::decode(&v.encode()).unwrap(), v);
    }
}
