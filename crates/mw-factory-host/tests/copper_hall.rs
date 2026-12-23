//! 铜厂端到端：照两张图纸整座搭好，进铜矿、细沙、煤、氧和水，出铜线、铜板、铜箔和铜排；电解按槽计产。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::HALL_PRINTS;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::BlockPos;

const ORIGIN: BlockPos = BlockPos::new(1, 1, 1);

/// 图纸上的一格在世界里的位置。
fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(ORIGIN.x + x, ORIGIN.y + y, ORIGIN.z + z)
}

const TERMINAL: [i32; 3] = [2, 1, 1];
const ORE: [i32; 3] = [0, 1, 2];
const SAND: [i32; 3] = [0, 1, 6];
const COAL: [i32; 3] = [0, 1, 10];
const OXYGEN: [i32; 3] = [0, 1, 15];
const WATER: [i32; 3] = [0, 1, 19];

/// 照图纸搭好，墙外接电源。
fn open(id: &str) -> Hall {
    let mut hall = Hall::open(None);
    let print = HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    for (cell, name) in print.layout() {
        hall.put(at(cell), name);
        if name == "port_energy_t4" {
            let [x, y, z] = cell;
            hall.put(at([x + 1, y, z]), "cable_t4");
            hall.put(at([x + 2, y, z]), "creative_source");
        }
    }
    hall.put(at(TERMINAL), "plant_terminal_copper");
    hall.flush();
    hall.run(20_000);
    hall
}

/// 进料口快空时补上。
fn feed(hall: &mut Hall) {
    for (port, key) in [(ORE, "copper_ore"), (SAND, "sand"), (COAL, "coal")] {
        let item = hall.item(key);
        let load = |m: &mut Machine| {
            let room = 64u32.saturating_sub(m.input.count(item));
            m.input.insert(item, room)
        };
        hall.state.industry.with_machine(at(port), load);
    }
    for (port, key) in [(OXYGEN, "oxygen"), (WATER, "water")] {
        let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
        let fill = |m: &mut Machine| {
            let mut tank = m.tanks_in[0].write().unwrap();
            let _ = tank.fill(fluid, 2_000);
        };
        hall.state.industry.with_machine(at(port), fill);
    }
}

/// 边补料边运转。
fn work(hall: &mut Hall, ms: u64) {
    for _ in 0..ms / 1_000 {
        feed(hall);
        hall.run(1_000);
    }
}

/// 全部出料口里有几件。
fn made(hall: &Hall, id: &str, key: &str) -> u32 {
    let print = HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    let outs = print.fixtures.iter().filter(|f| f.1 == "port_item_out");
    outs.map(|f| hall.output(at(f.0), key)).sum()
}

#[test]
fn the_workshop_turns_ore_into_wire() {
    let mut hall = open("copper_shop");
    work(&mut hall, 200_000);
    let view = hall.state.plant_view(at(TERMINAL)).unwrap();
    assert_eq!(view.devices, 11, "{view:?}");
    assert!(made(&hall, "copper_shop", "wire") > 0, "{view:?}");
    assert!(made(&hall, "copper_shop", "sulfur") > 0, "{view:?}");
    assert!(made(&hall, "copper_shop", "slag") > 0, "{view:?}");
    assert_ne!(view.stall, Some(Stall::Power), "{view:?}");
}

#[test]
fn the_full_hall_ships_every_product() {
    let mut hall = open("copper_hall");
    work(&mut hall, 300_000);
    let view = hall.state.plant_view(at(TERMINAL)).unwrap();
    assert_eq!(view.devices, 22, "{view:?}");
    for key in ["wire", "copper_plate", "copper_foil", "copper_busbar"] {
        assert!(made(&hall, "copper_hall", key) > 0, "{key} {view:?}");
    }
    // 阴极铜和阳极板留在厂里接着用。
    for key in ["copper_anode", "copper_cathode", "copper_matte"] {
        assert_eq!(made(&hall, "copper_hall", key), 0, "{key}");
    }
    assert_ne!(view.stall, Some(Stall::Power), "{view:?}");
}

/// 电解按槽计产：拆掉一半的槽，同样时间里成品明显变少，其余照常干活。
#[test]
fn taking_cells_away_takes_only_their_share() {
    let count = |cells_removed: i32| {
        let mut hall = open("copper_shop");
        for i in 0..cells_removed {
            // 从离柜子远的一头拆，剩下的槽仍挨着控制柜和配电柜。
            hall.put(at([14 - 3 * i, 1, 15]), "air");
        }
        work(&mut hall, 300_000);
        let wire = made(&hall, "copper_shop", "wire");
        let ingot = made(&hall, "copper_shop", "copper_ingot");
        (wire, ingot)
    };
    let full = count(0);
    let half = count(2);
    assert!(half.0 + half.1 > 0, "{half:?}");
    assert!(
        half.0 + half.1 * 2 < full.0 + full.1 * 2,
        "{half:?} {full:?}"
    );
}
