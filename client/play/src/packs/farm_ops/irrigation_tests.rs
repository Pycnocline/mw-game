//! 灌溉变化与离区重载的边界。除特别说明外，测试窗口全程晴朗。

use super::*;
use crate::packs::farm_data::{source_changed, water_changes, WHEAT_CROP_JSON};
use crate::packs::farm_save::{decode_plots, encode_plots};
use mw_crops::WILD_TRAITS;
use mw_genome::Climate;
use mw_world::{BlockDef, Chunk, AIR};
use std::collections::{BTreeMap, BTreeSet};

const POS: BlockPos = BlockPos::new(-1, 8, 8);
const STAGE: u64 = 9_091;
const WET: Water = [1, 0, 0, 0, 0, 0, 0, 0];

fn plant(water: Option<Water>) -> PlotCell {
    PlotCell {
        soil: Soil { nutrient: 100 },
        plot: Some(Plot::plant(0, WILD_TRAITS, 0)),
        water,
    }
}

fn grow(cell: &mut PlotCell, from: u64, to: u64, water: Water) {
    let crops = CropTable::from_json(WHEAT_CROP_JSON).unwrap();
    let env = PlotEnv {
        climate: Climate { temp: 2, humid: 1 },
        watered: water != DRY,
        below2: None,
    };
    advance_growth(
        &crops,
        cell.plot.as_mut().unwrap(),
        &mut cell.soil,
        Interval { from, to },
        env,
        cell.water.replace(water),
        |_| (false, u64::MAX),
    );
}

fn save(cell: &PlotCell) -> Vec<u8> {
    encode_plots(&BTreeMap::from([(POS, cell.clone())]))
}

#[test]
fn newly_seen_water_does_not_irrigate_the_past() {
    let mut once = plant(Some(DRY));
    grow(&mut once, 40_000, 42_000, WET);
    assert_eq!(once.soil.nutrient, 99);
    assert_eq!(
        once.plot.as_ref().unwrap().state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 40_000 + STAGE
        }
    );
    let mut split = plant(Some(DRY));
    grow(&mut split, 0, 39_999, DRY);
    let mut split = decode_plots(&save(&split)).unwrap().remove(&POS).unwrap();
    grow(&mut split, 40_000, 40_000, WET);
    grow(&mut split, 40_000, 42_000, WET);
    assert_eq!(split, once);
}

#[test]
fn removal_at_boundary_preserves_paid_stage_without_buying_the_next() {
    let mut once = plant(Some(WET));
    grow(&mut once, STAGE, 25_000, DRY);
    let plot = once.plot.as_ref().unwrap();
    assert_eq!(plot.state(), PlotState::Blocked(CropBlock::Dry));
    assert_eq!(plot.started_stage(), 1);
    assert_eq!(once.soil.nutrient, 99);
    let mut split = plant(Some(WET));
    grow(&mut split, 0, STAGE - 1, WET);
    grow(&mut split, STAGE, 25_000, DRY);
    assert_eq!(split, once);
    grow(&mut split, 25_000, 25_000, WET);
    assert_eq!(split.soil.nutrient, 98);
    assert_eq!(split.plot.as_ref().unwrap().started_stage(), 2);
}

#[test]
fn neighbor_water_survives_unload_save_and_reload_until_removed() {
    let mut world = World::new();
    let mut reg = Registry::new();
    let mut water = BlockDef::solid("test:water", 0);
    water.liquid = true;
    let water = reg.register(water).unwrap();
    let neighbor = POS.offset([1, 0, 0]);
    world.insert_chunk(POS.chunk(), Chunk::filled(AIR));
    world.insert_chunk(neighbor.chunk(), Chunk::filled(AIR));
    world.set_block(neighbor, water);
    assert!(source_changed(POS, &BTreeSet::from([neighbor.chunk()])));
    assert!(!source_changed(
        POS,
        &BTreeSet::from([POS.offset([32, 0, 0]).chunk()])
    ));
    let changes = WaterChanges::new();
    let mask = sample_water(&world, &reg, POS, DRY, &changes);
    assert_eq!(mask, WET);
    let source = world.remove_chunk(neighbor.chunk()).unwrap();
    assert_eq!(sample_water(&world, &reg, POS, mask, &changes), mask);
    let soil = world.remove_chunk(POS.chunk()).unwrap();
    let saved = save(&plant(Some(mask)));
    let mut cell = decode_plots(&saved).unwrap().remove(&POS).unwrap();
    let cached = sample_water(&world, &reg, POS, cell.water.unwrap(), &changes);
    grow(&mut cell, 0, 40_000, cached);
    assert_eq!(cell.plot.as_ref().unwrap().state(), PlotState::Mature);
    world.insert_chunk(POS.chunk(), soil);
    world.insert_chunk(neighbor.chunk(), source);
    world.set_block(neighbor, AIR);
    assert_eq!(sample_water(&world, &reg, POS, mask, &changes), DRY);
}

#[test]
fn delayed_catch_up_does_not_overwrite_a_replacement_block() {
    let mut world = World::new();
    let mut reg = Registry::new();
    let cover = reg.register(BlockDef::solid("test:cover", 0)).unwrap();
    let ripe = reg
        .register(BlockDef::solid(CROP_STAGE_BLOCKS[3], 0))
        .unwrap();
    let young = reg
        .register(BlockDef::solid(CROP_STAGE_BLOCKS[0], 0))
        .unwrap();
    let root = BlockPos::new(-1, 15, 8);
    let above = root.offset([0, 1, 0]);
    assert_ne!(above.chunk(), root.chunk());
    world.insert_chunk(above.chunk(), Chunk::filled(AIR));
    assert!(world.block(root).is_none());
    let mut dirty = BTreeSet::new();
    let events = world.drain_events();
    let _ = water_changes(&world, &reg, &events, &mut dirty);
    assert!(source_changed(root, &dirty));
    let mut cell = plant(Some(WET));
    grow(&mut cell, 0, 40_000, WET);
    for (id, expected) in [(young, ripe), (cover, cover), (AIR, AIR)] {
        world.set_block(above, id);
        sync_crop_block(&mut world, &reg, root, cell.plot.as_ref().unwrap());
        assert_eq!(world.block(above), Some(expected));
    }
}

#[test]
fn v1_without_water_still_loads_and_cache_is_checked() {
    let cell = plant(None);
    let legacy = save(&cell);
    assert_eq!(decode_plots(&legacy).unwrap()[&POS], cell);
    let mut initial = cell;
    grow(&mut initial, 40_000, 40_000, WET);
    assert_eq!(initial.plot.as_ref().unwrap().state(), PlotState::Mature);
    let mut cached = save(&plant(Some(WET)));
    assert!(cached.starts_with(&legacy));
    assert!(decode_plots(&cached[..cached.len() - 1]).is_err());
    *cached.last_mut().unwrap() = 255;
    assert!(decode_plots(&cached).is_err());
}

#[test]
fn edit_then_unload_tracks_remaining_sources_and_net_changes() {
    let mut world = World::new();
    let mut reg = Registry::new();
    let mut fluid = BlockDef::solid("test:water", 0);
    fluid.liquid = true;
    let water = reg.register(fluid).unwrap();
    let a = POS.offset([1, 0, 0]);
    let b = POS.offset([2, 0, 0]);
    let outside = POS.offset([5, 0, 0]);
    let neighbor = Chunk::filled(AIR);
    let mut counts = DRY;
    let mut edit_and_unload = |edits: &[(BlockPos, mw_world::BlockId)], initial: Chunk| {
        world.insert_chunk(a.chunk(), initial);
        let _ = world.drain_events();
        for &(p, block) in edits {
            world.set_block(p, block);
        }
        let saved = world.remove_chunk(a.chunk()).unwrap();
        let events = world.drain_events();
        let mut dirty = BTreeSet::new();
        let changes = water_changes(&world, &reg, &events, &mut dirty);
        assert!(source_changed(POS, &dirty));
        counts = sample_water(&world, &reg, POS, counts, &changes);
        (saved, counts)
    };
    let (saved, two) = edit_and_unload(&[(a, water), (b, water), (outside, water)], neighbor);
    assert_eq!(two, [2, 0, 0, 0, 0, 0, 0, 0]);
    let (saved, one) = edit_and_unload(&[(a, AIR), (b, AIR), (b, water)], saved);
    assert_eq!(one, WET);
    let (_, none) = edit_and_unload(&[(b, AIR)], saved);
    assert_eq!(none, DRY);
}
