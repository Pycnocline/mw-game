//! 灌溉变化与离区重载的边界。除特别说明外，测试窗口全程晴朗。
//! 期望值沿用旧单机实现的手算结果。旧 v1 字节由测试按文档布局独立拼出。

use super::support::{field, POS};
use super::sync_crop_block;
use crate::packs::farm::empty_farm;
use crate::packs::farm_data::{
    sample_water, source_changed, water_changes, Water, WaterChanges, CROP_STAGE_BLOCKS, DRY,
};
use crate::packs::farm_save::decode;
use crate::packs::farm_site::{pos_of, SharedSite};
use mw_crops::{Block as CropBlock, Plot, PlotState, Soil, WILD_TRAITS};
use mw_genome::Enc;
use mw_world::{BlockDef, Chunk, Registry, World, AIR};
use std::collections::BTreeSet;

const STAGE: u64 = 9_091;
const WET: Water = [1, 0, 0, 0, 0, 0, 0, 0];

#[test]
fn newly_seen_water_does_not_irrigate_the_past() {
    let mut once = field(0, Some(DRY));
    once.grow(40_000, 42_000, WET);
    assert_eq!(once.cell().nutrient, 99);
    assert_eq!(
        once.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 40_000 + STAGE
        }
    );
    let mut split = field(0, Some(DRY));
    split.grow(0, 39_999, DRY);
    let mut split = split.reload();
    split.grow(40_000, 40_000, WET);
    split.grow(40_000, 42_000, WET);
    assert_eq!(split.bytes(), once.bytes());
}

#[test]
fn removal_at_boundary_preserves_paid_stage_without_buying_the_next() {
    let mut once = field(0, Some(WET));
    once.grow(STAGE, 25_000, DRY);
    assert_eq!(once.state(), PlotState::Blocked(CropBlock::Dry));
    assert_eq!(once.cell().stage, 1);
    assert_eq!(once.cell().nutrient, 99);
    let mut split = field(0, Some(WET));
    split.grow(0, STAGE - 1, WET);
    split.grow(STAGE, 25_000, DRY);
    assert_eq!(split.bytes(), once.bytes());
    split.grow(25_000, 25_000, WET);
    assert_eq!(split.cell().nutrient, 98);
    assert_eq!(split.cell().stage, 2);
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
    let mut cell = field(0, Some(mask)).reload();
    let cached = sample_water(&world, &reg, POS, cell.water.unwrap(), &changes);
    cell.grow(0, 40_000, cached);
    assert_eq!(cell.state(), PlotState::Mature);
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
    let root = mw_world::BlockPos::new(-1, 15, 8);
    let above = root.offset([0, 1, 0]);
    assert_ne!(above.chunk(), root.chunk());
    world.insert_chunk(above.chunk(), Chunk::filled(AIR));
    assert!(mw_world::BlockAccess::block(&world, root).is_none());
    let mut dirty = BTreeSet::new();
    let events = world.drain_events();
    let _ = water_changes(&world, &reg, &events, &mut dirty);
    assert!(source_changed(root, &dirty));
    let mut cell = field(0, Some(WET));
    cell.grow(0, 40_000, WET);
    let stage = cell.cell().stage;
    let mut terrain = mw_mod_terrain::TerrainState::default();
    let above_chunk = [above.chunk().x, above.chunk().y, above.chunk().z];
    for (id, expected, expected_rev) in [(young, ripe, 1), (cover, cover, 1), (AIR, AIR, 1)] {
        world.set_block(above, id);
        let host = mw_mod_farm::host::FarmHost::new();
        sync_crop_block(&host, &mut world, &reg, &mut terrain, root, stage, 40_000);
        assert_eq!(mw_world::BlockAccess::block(&world, above), Some(expected));
        assert_eq!(terrain.rev(above_chunk), expected_rev);
    }
}

/// 旧版 v1：版本、数量、(坐标, 土壤, 植株)；缓存附录是 `MWI1` 加每格八字节。
fn legacy(water: Option<Water>) -> Vec<u8> {
    let mut e = Enc::default();
    e.u32(1).u32(1);
    e.u32(POS.x as u32).u32(POS.y as u32).u32(POS.z as u32);
    Soil { nutrient: 100 }.encode(&mut e);
    e.u8(1);
    Plot::plant(0, WILD_TRAITS, 0).encode(&mut e);
    if let Some(w) = water {
        e.u32(u32::from_le_bytes(*b"MWI1"));
        e.u64(u64::from_le_bytes(w));
    }
    e.finish()
}

#[test]
fn v1_without_water_still_loads_and_cache_is_checked() {
    let fresh = empty_farm(&SharedSite::new());
    let (farm, cache, _, _) = decode(&legacy(None), &fresh).unwrap();
    assert!(cache.is_empty());
    let cell = farm.cell_at(pos_of(POS)).unwrap();
    assert_eq!(cell.nutrient, 100);
    assert_eq!(
        cell.state,
        Some(PlotState::Growing {
            stage: 1,
            due_ms: 0
        })
    );
    let (_, cache, _, _) = decode(&legacy(Some(WET)), &fresh).unwrap();
    assert_eq!(cache[&POS], WET);
    let cached = legacy(Some(WET));
    assert!(decode(&cached[..cached.len() - 1], &fresh).is_err());
    let mut bad = cached;
    *bad.last_mut().unwrap() = 255;
    assert!(decode(&bad, &fresh).is_err());
    let mut twice = legacy(None);
    let entry = twice[8..].to_vec();
    twice[4..8].copy_from_slice(&2u32.to_le_bytes());
    twice.extend(entry);
    assert!(decode(&twice, &fresh).is_err());
}

#[test]
fn v2_round_trip_keeps_state_and_cache() {
    let mut cell = field(0, None);
    cell.grow(0, 20_000, WET);
    let saved = cell.saved();
    let back = cell.reload();
    assert_eq!(back.saved(), saved);
    assert_eq!(back.water, Some(WET));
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
    let mut edit_and_unload = |edits: &[(mw_world::BlockPos, mw_world::BlockId)],
                               initial: Chunk| {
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
