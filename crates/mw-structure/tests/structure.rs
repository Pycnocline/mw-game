use mw_structure::*;
use mw_world::{
    coord, BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry,
    World, AIR,
};

struct Rig {
    world: World,
    reg: Registry,
    ctl: BlockId,
    shell: BlockId,
    port: BlockId,
    cap: BlockId,
}

fn rig() -> Rig {
    let mut reg = Registry::new();
    let mut def = |n: &str, t| reg.register(BlockDef::solid(n, t)).unwrap();
    let (ctl, shell, port, cap) = (
        def("base:ctl", 1),
        def("base:shell", 2),
        def("base:port", 3),
        def("base:cap", 4),
    );
    let mut world = World::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    world.drain_events();
    Rig {
        world,
        reg,
        ctl,
        shell,
        port,
        cap,
    }
}

/// 3x3x3 box around a controller in the middle of the front face: a front wall
/// of shell with the controller, a port above it, and shell elsewhere.
const BOX: &str = r#"{
 "id": "box", "controllers": ["base:ctl"],
 "cells": [
  {"at": [-1,0,0], "blocks": ["base:shell"]}, {"at": [1,0,0], "blocks": ["base:shell"]},
  {"at": [0,1,0], "blocks": ["base:port"], "port": "item_in"},
  {"at": [0,-1,0], "blocks": ["base:shell"]},
  {"at": [0,0,-1], "blocks": ["base:shell"]},
  {"at": [0,0,1], "blocks": ["base:port", "base:shell"], "port": "power", "optional": true}
 ]}"#;

fn build_box(r: &mut Rig, at: BlockPos, bp: &Blueprint) {
    r.world.set_block(at, r.ctl);
    for c in &bp.cells {
        let [x, y, z] = c.at;
        let id = match &c.slot {
            Slot::Shell { .. } => r.shell,
            Slot::Port { .. } => r.port,
        };
        r.world.set_block(
            BlockPos::new(at.x + coord(x), at.y + coord(y), at.z + coord(z)),
            id,
        );
    }
}

#[test]
fn a_box_forms_breaks_with_the_exact_cell_and_forms_again() {
    let mut r = rig();
    let bp = Blueprint::from_json(BOX, &r.reg).unwrap();
    let at = BlockPos::new(4, 4, 4);
    build_box(&mut r, at, &bp);
    let Check::Formed(f) = check(&bp, at, &r.world) else {
        panic!("should be formed")
    };
    assert_eq!(f.cells.len(), 7);
    assert_eq!(f.ports.len(), 2);
    let hole = BlockPos::new(3, 4, 4);
    r.world.set_block(hole, AIR);
    let Check::Broken(rep) = check(&bp, at, &r.world) else {
        panic!("should be broken")
    };
    assert_eq!(rep.issues.len(), 1);
    assert_eq!(rep.issues[0].pos, hole);
    assert_eq!(rep.issues[0].found, Some(AIR));
    assert_eq!(rep.issues[0].expected, vec![r.shell]);
    r.world.set_block(hole, r.shell);
    assert!(matches!(check(&bp, at, &r.world), Check::Formed(_)));
}

#[test]
fn every_facing_is_recognised_with_the_same_ports() {
    let bp = Blueprint::from_json(BOX, &rig().reg).unwrap();
    let mut seen = vec![];
    for facing in Facing::ALL {
        let mut r = rig();
        let at = BlockPos::new(4, 4, 4);
        r.world.set_block(at, r.ctl);
        for c in &bp.cells {
            let [x, y, z] = facing.rotate(c.at);
            let id = match &c.slot {
                Slot::Shell { .. } => r.shell,
                Slot::Port { .. } => r.port,
            };
            r.world.set_block(
                BlockPos::new(at.x + coord(x), at.y + coord(y), at.z + coord(z)),
                id,
            );
        }
        let Check::Formed(f) = check(&bp, at, &r.world) else {
            panic!("{facing:?} should form")
        };
        assert_eq!(f.facing, facing);
        let mut kinds: Vec<_> = f.ports.iter().map(|p| p.1).collect();
        kinds.sort();
        seen.push(kinds);
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
}

const FURNACE: &str = r#"{
 "id": "furnace", "controllers": ["base:ctl"],
 "cells": [{"at": [0,-1,0], "blocks": ["base:shell"]}],
 "telescope": {"step": [0,0,1], "min": 3, "max": 7,
   "cells": [{"at": [0,0,1], "blocks": ["base:shell"]}],
   "tail": [{"at": [0,0,1], "blocks": ["base:cap"]}]}}"#;

fn furnace(r: &mut Rig, at: BlockPos, segments: i32) {
    r.world.set_block(at, r.ctl);
    r.world
        .set_block(BlockPos::new(at.x, at.y - 1, at.z), r.shell);
    for k in 0..segments {
        r.world
            .set_block(BlockPos::new(at.x, at.y, at.z + 1 + coord(k)), r.shell);
    }
    r.world
        .set_block(BlockPos::new(at.x, at.y, at.z + 1 + coord(segments)), r.cap);
}

#[test]
fn a_telescoping_section_reports_its_length_or_the_shortfall() {
    let r0 = rig();
    let bp = Blueprint::from_json(FURNACE, &r0.reg).unwrap();
    let at = BlockPos::new(4, 4, 4);
    for n in [3, 5, 7] {
        let mut r = rig();
        furnace(&mut r, at, n);
        let Check::Formed(f) = check(&bp, at, &r.world) else {
            panic!("{n} segments should form")
        };
        assert_eq!(f.segments, n as u32);
    }
    let mut r = rig();
    furnace(&mut r, at, 2);
    let Check::Broken(rep) = check(&bp, at, &r.world) else {
        panic!("2 segments is below the minimum")
    };
    // The shortest length is reported: segment 3 and the cap are wrong.
    assert_eq!(rep.segments, 3);
    assert!(rep.issues.iter().any(|i| i.pos == BlockPos::new(4, 4, 7)));
}

#[test]
fn the_report_picks_the_attempt_with_the_fewest_problems() {
    let mut r = rig();
    let bp = Blueprint::from_json(BOX, &r.reg).unwrap();
    let at = BlockPos::new(4, 4, 4);
    build_box(&mut r, at, &bp);
    r.world.set_block(BlockPos::new(3, 4, 4), AIR);
    r.world.set_block(BlockPos::new(4, 3, 4), AIR);
    r.world.set_block(BlockPos::new(4, 5, 4), r.shell); // wrong block for the port
    let Check::Broken(rep) = check(&bp, at, &r.world) else {
        panic!()
    };
    assert_eq!(rep.facing, Facing::North);
    assert_eq!(rep.issues.len(), 3);
    let at_pos = |p: BlockPos| rep.issues.iter().find(|i| i.pos == p).unwrap();
    assert_eq!(at_pos(BlockPos::new(4, 5, 4)).found, Some(r.shell));
    assert_eq!(at_pos(BlockPos::new(4, 5, 4)).expected, vec![r.port]);
}

#[test]
fn an_optional_port_may_stay_empty_but_then_is_not_a_port() {
    let mut r = rig();
    let bp = Blueprint::from_json(BOX, &r.reg).unwrap();
    let at = BlockPos::new(4, 4, 4);
    build_box(&mut r, at, &bp);
    r.world.set_block(BlockPos::new(4, 4, 5), AIR);
    let Check::Formed(f) = check(&bp, at, &r.world) else {
        panic!("empty optional port still forms")
    };
    assert_eq!(f.ports.len(), 1);
}

#[test]
fn only_structures_a_change_can_reach_are_rechecked() {
    let mut r = rig();
    let bp = Blueprint::from_json(BOX, &r.reg).unwrap();
    let mut s = Structures::default();
    s.add_blueprint(bp.clone());
    let at = BlockPos::new(4, 4, 4);
    build_box(&mut r, at, &bp);
    let ev = r.world.drain_events();
    let out = s.on_events(&r.world, &ev);
    assert!(
        matches!(out.last(), Some(StructureEvent::Formed { .. })),
        "{out:?}"
    );
    // One structure, one check per batch of events, however many blocks changed.
    let after_build = s.checks_run();
    assert!(after_build <= 2, "{after_build}");

    // A block far away: no check at all.
    r.world.set_block(BlockPos::new(-20, 4, -20), r.shell);
    let ev = r.world.drain_events();
    assert!(s.on_events(&r.world, &ev).is_empty());
    assert_eq!(s.checks_run(), after_build);

    // Breaking a shell block reports once; the same state again reports nothing.
    r.world.set_block(BlockPos::new(3, 4, 4), AIR);
    let ev = r.world.drain_events();
    let out = s.on_events(&r.world, &ev);
    assert!(
        matches!(&out[..], [StructureEvent::Broken { report, .. }] if report.issues.len() == 1)
    );
    r.world.set_block(BlockPos::new(3, 4, 4), r.shell);
    let ev = r.world.drain_events();
    let out = s.on_events(&r.world, &ev);
    assert!(matches!(&out[..], [StructureEvent::Formed { .. }]));
}

#[test]
fn removing_the_controller_stops_tracking_and_scanning_finds_existing_ones() {
    let mut r = rig();
    let bp = Blueprint::from_json(BOX, &r.reg).unwrap();
    let at = BlockPos::new(4, 4, 4);
    build_box(&mut r, at, &bp);
    r.world.drain_events();
    let mut s = Structures::default();
    s.add_blueprint(bp);
    let out = s.scan_chunk(&r.world, ChunkPos::new(0, 0, 0));
    assert!(matches!(&out[..], [StructureEvent::Formed { controller, .. }] if *controller == at));
    assert_eq!(s.controllers().count(), 1);
    // Scanning again finds nothing new.
    assert!(s.scan_chunk(&r.world, ChunkPos::new(0, 0, 0)).is_empty());
    r.world.set_block(at, AIR);
    let ev = r.world.drain_events();
    let out = s.on_events(&r.world, &ev);
    assert_eq!(out, vec![StructureEvent::Removed { controller: at }]);
    assert!(s.state(at).is_none());
    assert_eq!(r.world.block(at), Some(AIR));
}

#[test]
fn bad_blueprints_are_rejected() {
    let r = rig();
    let bad = BOX.replace(
        "base:port\"], \"port\": \"item_in",
        "base:nope\"], \"port\": \"item_in",
    );
    assert!(Blueprint::from_json(&bad, &r.reg).is_err());
    let inverted = FURNACE.replace("\"min\": 3, \"max\": 7", "\"min\": 8, \"max\": 7");
    assert!(Blueprint::from_json(&inverted, &r.reg).is_err());
    assert!(r.reg.lookup("base:ctl").is_some());
}
