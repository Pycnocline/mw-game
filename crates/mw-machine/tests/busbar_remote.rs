//! Remote stations: paired links, upkeep, unloaded chunks and saves.

mod busbar_rig;
use busbar_rig::*;
use mw_machine::{RemoteLinksSave, REMOTE_UPKEEP};
use mw_save::Persist;
use mw_world::BlockPos;
use mw_world::{ChunkPos, AIR};

/// Two bases a thousand blocks apart, joined by a pair of stations.
fn remote(site: &mut Site) -> (BlockPos, BlockPos) {
    site.put(at(0), GEN);
    site.put(at(1), CABLE);
    let (a, b) = (at(2), at(1_002));
    site.put(a, REMOTE);
    site.put(at(1_000), CABLE);
    site.put(at(1_001), CABLE);
    site.put(b, REMOTE);
    (a, b)
}

#[test]
fn remote_pair_carries_power_and_charges_upkeep_at_both_ends() {
    let mut site = Site::new(3, 2_000);
    let (a, b) = remote(&mut site);
    site.supply(at(0), 2_000);
    let granted = site.load(at(1_000), &[500]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![0], "not paired yet");
    site.factory.pair_remote(a, b).unwrap();
    site.run(2_000);
    assert_eq!(*granted.lock().unwrap(), vec![500]);
    // The source gives the load, plus upkeep for its own end and the far end.
    let out = site.factory.plant.flows().source_out[0];
    assert_eq!(out, 500 + 2 * REMOTE_UPKEEP);
}

#[test]
fn remote_capacity_limits_a_whole_batch() {
    let mut site = Site::new(7, 100_000);
    let (a, b) = remote(&mut site);
    site.factory.pair_remote(a, b).unwrap();
    site.supply(at(0), 100_000);
    // The upkeep at the far end rides the same link, so 9,800 still fits.
    let granted = site.load(at(1_000), &[9_800, 400]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![9_800, 0]);
}

#[test]
fn remote_pair_keeps_working_while_a_chunk_is_unloaded_and_survives_a_save() {
    let mut site = Site::new(3, 2_000);
    let (a, b) = remote(&mut site);
    site.factory.pair_remote(a, b).unwrap();
    site.supply(at(0), 2_000);
    let granted = site.load(at(1_000), &[300]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);
    // The far chunk leaves view: the base keeps running, same grant.
    let far: ChunkPos = b.chunk();
    site.world.remove_chunk(far);
    let events = site.world.drain_events();
    site.factory.on_events(&site.world, &events);
    site.run(5_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);

    let bytes = RemoteLinksSave {
        factory: &mut site.factory,
    }
    .save_state();
    let mut fresh = Site::new(3, 2_000);
    let (a2, b2) = remote(&mut fresh);
    assert_eq!((a, b), (a2, b2));
    RemoteLinksSave {
        factory: &mut fresh.factory,
    }
    .load_state(&bytes)
    .unwrap();
    assert_eq!(fresh.factory.cables.remote_pairs(), vec![(a, b)]);
    fresh.supply(at(0), 2_000);
    let granted = fresh.load(at(1_000), &[300]);
    fresh.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);
    // Breaking a station ends the pair.
    fresh.put(b, AIR);
    assert!(fresh.factory.cables.remote_pairs().is_empty());
}

#[test]
fn a_remote_station_can_sit_right_against_a_generator() {
    let mut site = Site::new(3, 2_000);
    site.put(at(0), GEN);
    let (a, b) = (at(1), at(1_002));
    site.put(a, REMOTE);
    site.put(at(1_000), CABLE);
    site.put(at(1_001), CABLE);
    site.put(b, REMOTE);
    site.factory.pair_remote(a, b).unwrap();
    site.supply(at(0), 2_000);
    let granted = site.load(at(1_000), &[300]);
    site.run(1_000);
    assert_eq!(*granted.lock().unwrap(), vec![300]);
}
