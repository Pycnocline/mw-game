//! 开门：上下两半一起改且只改一次、开着的门仍能点、缺块时等待、拒绝后状态不变。
mod lifekit;

use lifekit::terrain::{DOOR_LC, DOOR_LO, DOOR_UC, DOOR_UO, STONE};
use lifekit::*;
use mw_actions::life::LifeAction;
use mw_mod_terrain::chunk_of;
use mw_runtime::action::{Pin, Reject, Scope, ScopeKey};

const UPPER: [i32; 3] = [0, 66, 2];

fn door() -> LifeAction {
    LifeAction::Door { lower: AHEAD }
}

fn closed() -> World {
    let mut w = World::new();
    w.put_block(AHEAD, DOOR_LC);
    w.put_block(UPPER, DOOR_UC);
    w
}

#[test]
fn both_halves_flip_together_and_only_once() {
    let mut w = closed();
    let pin = Pin {
        scope: Scope {
            domain: mw_mod_terrain::TERRAIN_ID,
            key: ScopeKey::Chunk(chunk_of(AHEAD)),
        },
        rev: w.terrain.state.rev(chunk_of(AHEAD)),
    };
    let mut req = w.request(ME, door());
    req.expect = vec![pin];
    let out = w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks[&AHEAD], DOOR_LO);
    assert_eq!(w.terrain.blocks[&UPPER], DOOR_UO);
    assert_eq!(out.output[0], 11);
    assert!(out.ledger.0.is_empty(), "开门不动物品");

    // 同一份请求原号重放：区块修订已变，被拒，门没有被开了又关。
    let before = w.digest();
    assert!(matches!(w.exec(&req), Err(Reject::Stale { .. })));
    assert_eq!(w.digest(), before);
    assert_eq!(w.terrain.blocks[&AHEAD], DOOR_LO);
    assert_eq!(w.terrain.blocks[&UPPER], DOOR_UO);
}

#[test]
fn open_door_can_be_closed_again() {
    let mut w = closed();
    let req = w.request(ME, door());
    w.exec(&req).unwrap();
    let again = w.request(ME, door());
    w.exec(&again).unwrap();
    assert_eq!(w.terrain.blocks[&AHEAD], DOOR_LC);
    assert_eq!(w.terrain.blocks[&UPPER], DOOR_UC);
}

#[test]
fn missing_chunk_for_either_half_waits_without_change() {
    let mut w = closed();
    // 上半格在另一个区块：把它标为未加载，整条拒绝，下半不动。
    let at = [0, mw_world::CHUNK_SIZE * 4 - 1, 2];
    assert_ne!(chunk_of(at), chunk_of([at[0], at[1] + 1, at[2]]));
    w.terrain.blocks.clear();
    w.put_block(at, DOOR_LC);
    w.put_block([at[0], at[1] + 1, at[2]], DOOR_UC);
    w.terrain
        .unloaded
        .insert(chunk_of([at[0], at[1] + 1, at[2]]));
    let before = w.digest();
    let req = w.request(ME, LifeAction::Door { lower: at });
    assert_eq!(w.exec(&req).unwrap_err(), Reject::Missing);
    assert_eq!(w.digest(), before);
    assert_eq!(w.terrain.blocks[&at], DOOR_LC);
    // 区块到齐后同一请求就能办成，两半一起开。
    w.terrain.unloaded.clear();
    w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks[&at], DOOR_LO);
    assert_eq!(w.terrain.blocks[&[at[0], at[1] + 1, at[2]]], DOOR_UO);
}

#[test]
fn not_a_door_or_dead_player_or_far_away_is_rejected_unchanged() {
    let mut w = World::new();
    w.put_block(AHEAD, STONE);
    let before = w.digest();
    let req = w.request(ME, door());
    assert_eq!(w.exec(&req).unwrap_err(), Reject::Missing);
    assert_eq!(w.digest(), before);

    let mut w = closed();
    w.kill(ME);
    let req = w.request(ME, door());
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.terrain.blocks[&AHEAD], DOOR_LC);

    let mut w = World::new();
    w.put_block([0, 65, 40], DOOR_LC);
    w.put_block([0, 66, 40], DOOR_UC);
    let req = w.request(ME, LifeAction::Door { lower: [0, 65, 40] });
    assert_eq!(w.exec(&req).unwrap_err(), Reject::OutOfReach);
}
