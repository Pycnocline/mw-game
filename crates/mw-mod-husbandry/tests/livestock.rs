//! 个体畜牧规则集成测试：三物种、挤奶剪毛冷却、手喂繁殖、幼体催熟、散养产蛋与清理。

use mw_mod_husbandry::host::{
    actor_specs, hunt_yield, walker, Cell, HusbandryHost, PastureHost, PenPos, Stray,
    ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, ANIMAL_FOWL_KIND, BUCKET_ITEM, EGG_ITEM, FLEECE_ITEM,
    FODDER_ITEM, MILK_ITEM, SHEARS_ITEM,
};
use mw_mod_husbandry::{
    pasture_defs, AnimalStatus, AnimalUse, BREED_COOLDOWN_MS, DIRECT_JUVENILE_MS,
    EGG_LAY_INTERVAL_MS, PASTURE_SPECIES, SHEAR_YIELD,
};
use mw_runtime::local::Interval;
use mw_runtime::Coord;

#[derive(Default)]
struct Fake {
    strays: Vec<Stray>,
    spawned: Vec<(String, [Coord; 3])>,
    dropped: Vec<(PenPos, String, u32)>,
    block_spawn: bool,
}

impl PastureHost for Fake {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        0
    }
    fn cell(&self, _: PenPos) -> Option<Cell> {
        None
    }
    fn strays(&self) -> Vec<Stray> {
        self.strays.clone()
    }
    fn spawn(&mut self, species: &str, pos_mm: [Coord; 3]) -> Option<u64> {
        if self.block_spawn {
            return None;
        }
        self.spawned.push((species.into(), pos_mm));
        Some(500 + self.spawned.len() as u64)
    }
    fn drop_item(&mut self, at: PenPos, item: &str, n: u32) {
        self.dropped.push((at, item.into(), n));
    }
    fn auto_collect(&self) -> bool {
        false
    }
}

fn step(host: &mut HusbandryHost, fake: &mut Fake, from: u64, to: u64) {
    host.step(to, &[], Interval { from, to }, fake);
}

#[test]
fn fleece_species_specs_and_hunt_yield() {
    assert_eq!(PASTURE_SPECIES[2], ANIMAL_FLEECE_KIND);
    assert_eq!(hunt_yield(ANIMAL_FLEECE_KIND), Some(2));
    assert_eq!(walker(ANIMAL_FLEECE_KIND), Some((350, 850)));
    let specs = actor_specs();
    assert_eq!(specs.len(), 3);
    assert_eq!(specs[2].0, ANIMAL_FLEECE_KIND);
    assert_eq!(specs[2].1.height_mm, 1_050);
    let defs = pasture_defs();
    assert_eq!(defs.len(), 3);
    assert_eq!(defs[2].id, "fleece");
    assert_eq!(defs[2].cycle_ms, 12_000);
    assert_eq!(defs[2].feed_micro, 1_000);
    assert_eq!(defs[2].products, vec![(FLEECE_ITEM.into(), 2_000)]);
    assert_eq!(defs[2].gestation_ms, 8_000);
    assert_eq!(defs[2].juvenile_ms, 6_000);
}

#[test]
fn milk_and_shear_cooldowns_persist_and_reset() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake::default();
    assert_eq!(
        host.interact_animal(1, ANIMAL_DAIRY_KIND, BUCKET_ITEM, 1_000, &mut fake),
        AnimalUse::Milked {
            item: MILK_ITEM,
            count: 1
        }
    );
    assert_eq!(
        host.interact_animal(1, ANIMAL_DAIRY_KIND, BUCKET_ITEM, 10_000, &mut fake),
        AnimalUse::Cooldown {
            remaining_ms: 51_000
        }
    );
    assert_eq!(
        host.interact_animal(2, ANIMAL_FLEECE_KIND, SHEARS_ITEM, 2_000, &mut fake),
        AnimalUse::Sheared {
            item: FLEECE_ITEM,
            count: SHEAR_YIELD
        }
    );
    assert_eq!(host.animal_status(2, 12_000).wool_cooldown_ms, 50_000);
    let mut back = HusbandryHost::new();
    back.load(Some(&host.save()), None).unwrap();
    assert_eq!(back.animal_status(1, 11_000).milk_cooldown_ms, 50_000);
    assert_eq!(back.animal_status(2, 12_000).wool_cooldown_ms, 50_000);
    assert_eq!(
        back.interact_animal(1, ANIMAL_DAIRY_KIND, BUCKET_ITEM, 61_000, &mut fake),
        AnimalUse::Milked {
            item: MILK_ITEM,
            count: 1
        }
    );
    assert_eq!(
        back.interact_animal(2, ANIMAL_FLEECE_KIND, SHEARS_ITEM, 62_000, &mut fake),
        AnimalUse::Sheared {
            item: FLEECE_ITEM,
            count: 2
        }
    );
}

#[test]
fn hand_feeding_breeds_at_midpoint_and_juvenile_blocks_harvest() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![
            Stray {
                id: 10,
                species: ANIMAL_FLEECE_KIND.into(),
                pos_mm: [2_000, 4_000, 6_000],
            },
            Stray {
                id: 11,
                species: ANIMAL_FLEECE_KIND.into(),
                pos_mm: [6_000, 4_000, 10_000],
            },
        ],
        ..Fake::default()
    };
    assert_eq!(
        host.interact_animal(10, ANIMAL_FLEECE_KIND, FODDER_ITEM, 0, &mut fake),
        AnimalUse::FedLove
    );
    assert_eq!(
        host.interact_animal(10, ANIMAL_FLEECE_KIND, FODDER_ITEM, 5_000, &mut fake),
        AnimalUse::AlreadyInLove
    );
    assert_eq!(
        host.interact_animal(11, ANIMAL_FLEECE_KIND, FODDER_ITEM, 5_000, &mut fake),
        AnimalUse::Bred { baby_id: 501 }
    );
    assert_eq!(
        fake.spawned,
        vec![(ANIMAL_FLEECE_KIND.into(), [4_000, 4_000, 8_000])]
    );
    assert_eq!(
        host.animal_status(501, 5_000).juvenile_remaining_ms,
        Some(DIRECT_JUVENILE_MS)
    );
    assert_eq!(
        host.interact_animal(501, ANIMAL_FLEECE_KIND, SHEARS_ITEM, 5_000, &mut fake),
        AnimalUse::Juvenile {
            remaining_ms: DIRECT_JUVENILE_MS
        }
    );
    assert_eq!(
        host.interact_animal(501, ANIMAL_FLEECE_KIND, FODDER_ITEM, 5_000, &mut fake),
        AnimalUse::FedJuvenile {
            remaining_ms: 22_500,
            matured: false
        }
    );
    assert_eq!(
        host.interact_animal(10, ANIMAL_FLEECE_KIND, FODDER_ITEM, 10_000, &mut fake),
        AnimalUse::Cooldown {
            remaining_ms: BREED_COOLDOWN_MS - 5_000
        }
    );
    host.on_actor_removed(501);
    assert_eq!(host.animal_status(501, 5_000), AnimalStatus::default());
}

#[test]
fn free_range_chicken_lays_at_block_pos_with_capped_catchup() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![Stray {
            id: 20,
            species: ANIMAL_FOWL_KIND.into(),
            pos_mm: [-1_200, 5_000, 3_400],
        }],
        ..Fake::default()
    };
    step(&mut host, &mut fake, 0, 1_000);
    assert!(fake.dropped.is_empty());
    step(&mut host, &mut fake, 1_000, 1_000 + EGG_LAY_INTERVAL_MS - 1);
    assert!(fake.dropped.is_empty());
    step(&mut host, &mut fake, 120_999, 500_000);
    assert_eq!(fake.dropped, vec![([-2, 5, 3], EGG_ITEM.into(), 1)]);
}

#[test]
fn penned_chicken_does_not_free_range_lay_eggs() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![Stray {
            id: 30,
            species: ANIMAL_FOWL_KIND.into(),
            pos_mm: [3_500, 4_000, 5_500],
        }],
        ..Fake::default()
    };
    host.feed([3, 4, 5], 0, &mut fake);
    step(&mut host, &mut fake, 0, 1);
    assert!(host.penned(30));
    step(&mut host, &mut fake, 1, 1 + EGG_LAY_INTERVAL_MS + 10_000);
    assert!(fake.dropped.is_empty());
    host.on_actor_removed(30);
    assert!(!host.penned(30));
}

#[test]
fn failed_spawn_keeps_love_state_and_step_pairs_in_love_adults() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![
            Stray {
                id: 1,
                species: ANIMAL_DAIRY_KIND.into(),
                pos_mm: [0, 0, 0],
            },
            Stray {
                id: 2,
                species: ANIMAL_DAIRY_KIND.into(),
                pos_mm: [4_000, 0, 0],
            },
        ],
        block_spawn: true,
        ..Fake::default()
    };
    assert_eq!(
        host.interact_animal(1, ANIMAL_DAIRY_KIND, FODDER_ITEM, 0, &mut fake),
        AnimalUse::FedLove
    );
    assert_eq!(
        host.interact_animal(2, ANIMAL_DAIRY_KIND, FODDER_ITEM, 1_000, &mut fake),
        AnimalUse::FedLove
    );
    assert!(host.animal_status(1, 1_000).in_love);
    assert!(host.animal_status(2, 1_000).in_love);
    fake.block_spawn = false;
    step(&mut host, &mut fake, 1_000, 2_000);
    assert_eq!(
        fake.spawned,
        vec![(ANIMAL_DAIRY_KIND.into(), [2_000, 0, 0])]
    );
    assert!(!host.animal_status(1, 2_000).in_love);
    assert_eq!(
        host.animal_status(501, 2_000).juvenile_remaining_ms,
        Some(DIRECT_JUVENILE_MS)
    );
}
