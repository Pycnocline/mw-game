//! 宝库谜题接线：用最小的方块表与世界验证电路板转向、点灯与裂纹凿开。

use mw_mod_blocks::puzzles::{chisel, rotate, state_blocks, wire_name, Rotated, CRACKED, WIRES};
use mw_world::{
    coord, BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

fn fixture() -> (Registry, World) {
    let mut reg = Registry::new();
    let plain = [
        "vault_board_circuit",
        "vault_source",
        "vault_lamp",
        "vault_wire_cross",
        "vault_wire_straight",
        "vault_wire_corner",
        "vault_wire_tee",
    ];
    for k in plain.iter().chain(&CRACKED) {
        reg.register(BlockDef::solid(&format!("base:{k}"), 1))
            .unwrap();
    }
    for n in state_blocks() {
        reg.register(BlockDef::solid(&n, 1)).unwrap();
    }
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    (reg, world)
}

fn put(world: &mut World, reg: &Registry, name: &str, x: i32, z: i32) -> BlockPos {
    let at = BlockPos::new(coord(x), 1, coord(z));
    world.set_block_with(at, reg.lookup(name).unwrap(), reg);
    at
}

fn is(world: &World, reg: &Registry, at: BlockPos, name: &str) -> bool {
    world.block(at) == reg.lookup(name)
}

#[test]
fn state_blocks_are_nine_turns_then_the_lit_lamp() {
    let names = state_blocks();
    assert_eq!(names.len(), 10);
    assert_eq!(names[0], "base:vault_wire_straight_r1");
    assert_eq!(names[3], "base:vault_wire_corner_r1");
    assert_eq!(names[8], "base:vault_wire_tee_r3");
    assert_eq!(names[9], "base:vault_lamp_lit");
    assert_eq!(WIRES.len(), 3);
    assert_eq!(wire_name("vault_wire_tee", 4), "base:vault_wire_tee");
}

#[test]
fn one_turn_connects_source_to_lamp_and_another_cuts_it() {
    let (reg, mut w) = fixture();
    // 板面西北角 (2,2)，第 0 行从 z=3 起、第 0 列从 x=3 起。
    put(&mut w, &reg, "base:vault_board_circuit", 2, 2);
    put(&mut w, &reg, "base:vault_source", 3, 3);
    let wire = put(&mut w, &reg, "base:vault_wire_straight", 4, 3);
    let lamp = put(&mut w, &reg, "base:vault_lamp", 5, 3);
    // 直线原本南北向，接不到东边的电源；转一次变东西向，灯通电。
    let got = rotate(&mut w, &reg, wire);
    assert_eq!(
        got,
        Some(Rotated {
            lit: 1,
            lamps: 1,
            solved: true
        })
    );
    assert!(is(&w, &reg, wire, "base:vault_wire_straight_r1"));
    assert!(is(&w, &reg, lamp, "base:vault_lamp_lit"));
    // 再转一次又变回南北向，灯熄灭。
    assert_eq!(rotate(&mut w, &reg, wire).map(|r| r.solved), Some(false));
    assert!(is(&w, &reg, lamp, "base:vault_lamp"));
}

#[test]
fn a_corner_wraps_after_four_turns() {
    let (reg, mut w) = fixture();
    put(&mut w, &reg, "base:vault_board_circuit", 2, 2);
    put(&mut w, &reg, "base:vault_source", 3, 3);
    let corner = put(&mut w, &reg, "base:vault_wire_corner", 3, 4);
    let lamp = put(&mut w, &reg, "base:vault_lamp", 4, 4);
    // 转角原本开向北与东：北连电源，东连灯。转 1、2、3 次都断开，第 4 次回到原样重新接通。
    for turns in 1..=3 {
        let r = rotate(&mut w, &reg, corner).unwrap();
        assert!(!r.solved, "转 {turns} 次不应接通");
    }
    assert!(is(&w, &reg, corner, "base:vault_wire_corner_r3"));
    assert!(is(&w, &reg, lamp, "base:vault_lamp"));
    assert!(rotate(&mut w, &reg, corner).unwrap().solved);
    assert!(is(&w, &reg, corner, "base:vault_wire_corner"));
    assert!(is(&w, &reg, lamp, "base:vault_lamp_lit"));
}

#[test]
fn wires_off_the_board_and_fixed_parts_do_not_turn() {
    let (reg, mut w) = fixture();
    let loose = put(&mut w, &reg, "base:vault_wire_tee", 10, 10);
    assert_eq!(rotate(&mut w, &reg, loose), None);
    assert!(is(&w, &reg, loose, "base:vault_wire_tee"));
    put(&mut w, &reg, "base:vault_board_circuit", 2, 2);
    let src = put(&mut w, &reg, "base:vault_source", 3, 3);
    let cross = put(&mut w, &reg, "base:vault_wire_cross", 4, 3);
    assert_eq!(rotate(&mut w, &reg, src), None);
    assert_eq!(rotate(&mut w, &reg, cross), None);
    // 板面是 6×6：第 7 列已在板外。
    let far = put(&mut w, &reg, "base:vault_wire_tee", 9, 3);
    assert_eq!(rotate(&mut w, &reg, far), None);
}

#[test]
fn cracked_surfaces_open_only_with_a_pickaxe_and_stay_open() {
    let (reg, mut w) = fixture();
    for (i, k) in CRACKED.iter().enumerate() {
        let at = put(&mut w, &reg, &format!("base:{k}"), 1 + i as i32, 1);
        assert!(!chisel(&mut w, &reg, at, false));
        assert!(is(&w, &reg, at, &format!("base:{k}")));
        assert!(chisel(&mut w, &reg, at, true));
        assert_eq!(w.block(at), Some(AIR));
        assert!(!chisel(&mut w, &reg, at, true), "空位不能再凿");
    }
    let plain = put(&mut w, &reg, "base:vault_source", 8, 8);
    assert!(!chisel(&mut w, &reg, plain, true));
}
