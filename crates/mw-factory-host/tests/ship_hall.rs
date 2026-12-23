//! 造船厂端到端：照一键图纸搭好、供料，出来的只有整船。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::HALL_PRINTS;
use mw_machine::Machine;
use mw_world::{BlockAccess, BlockPos, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

/// 照图纸搭好，每个能量口往北接一格线和一台电源；返回厂房和各进料口、出料口。
fn raise(id: &str) -> (Hall, Vec<BlockPos>, Vec<BlockPos>) {
    let print = HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    let mut hall = Hall::open(None);
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for (x, z) in (-far..=far).flat_map(|x| (-far..=far).map(move |z| (x, z))) {
        for y in 4..9 {
            let empty = Chunk::filled(AIR);
            hall.world.insert_chunk(ChunkPos::new(x, y, z), empty);
        }
    }
    hall.world.drain_events();
    hall.put(TERMINAL, print.terminal_block);
    let look = |p| hall.world.block(p);
    let plan = print.plan(&hall.reg, TERMINAL, 0, look).unwrap();
    for (at, block) in plan.gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    let (mut ins, mut outs) = (Vec::new(), Vec::new());
    for (cell, name) in print.layout() {
        let at = TERMINAL.offset([0, 1, 2].map(|i| cell[i] - print.terminal[i]));
        match name {
            "port_item_in" => ins.push(at),
            "port_item_out" => outs.push(at),
            "port_energy_t5" => {
                hall.put(at.offset([0, 0, -1]), "cable_t5");
                hall.put(at.offset([0, 0, -2]), "creative_source");
            }
            _ => {}
        }
    }
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed, "{view:?}");
    (hall, ins, outs)
}

/// 每样料一个进料口，一次放不下就等它收走再放。
fn stock(hall: &mut Hall, ins: &[BlockPos], goods: &[(&str, u32)]) {
    let mut left: Vec<_> = goods.iter().map(|&(k, n)| (hall.item(k), n)).collect();
    for _ in 0..200 {
        for (&at, (item, n)) in ins.iter().zip(&mut left) {
            let some = (*n).min(16);
            let load = |m: &mut Machine| m.input.insert(*item, some);
            *n -= hall.state.industry.with_machine(at, load).unwrap();
        }
        if left.iter().all(|l| l.1 == 0) {
            return;
        }
        hall.run(500);
    }
    panic!("放不进去：{left:?}");
}

/// 一条船要 27 个分段：焊接一批 4 段、涂装一批 4 段，得做 28 段，用 56 块船体板（56 钢板）和 7 份涂料。
/// 舵一批两片用 4 钢板，螺旋桨 6 铜板；发动机 6 台和核心 1 个是现成的。按这个数给料，正好出一条。
#[test]
fn the_hall_turns_plate_into_one_boat() {
    let (mut hall, ins, outs) = raise("ship_hall");
    let goods = [
        ("plate_steel", 60),
        ("paint_white", 7),
        ("copper_plate", 6),
        ("vehicle_engine", 6),
        ("vehicle_core", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(300_000);
    assert_eq!(hall.output(outs[0], "vehicle_kit_boat"), 1);
    for part in ["hull_plate", "hull_block", "hull_painted", "hull_joined"] {
        assert_eq!(hall.output(outs[0], part), 0, "{part} 不该出厂");
    }
}

/// 船台车间没有螺旋桨和舵的工位，用现成的；缺舵时合拢好的船体等着，补上才下线。
#[test]
fn the_slipway_shop_waits_for_a_missing_rudder() {
    let (mut hall, ins, outs) = raise("ship_shop");
    let goods = [
        ("plate_steel", 56),
        ("paint_white", 7),
        ("vehicle_propeller", 1),
        ("vehicle_engine", 6),
        ("vehicle_core", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(500_000);
    assert_eq!(hall.output(outs[0], "vehicle_kit_boat"), 0);
    stock(&mut hall, &ins, &[("vehicle_fin", 2)]);
    hall.run(120_000);
    assert_eq!(hall.output(outs[0], "vehicle_kit_boat"), 1);
}
