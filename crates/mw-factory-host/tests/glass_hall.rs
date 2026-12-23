//! 玻璃厂端到端：细沙、石灰岩和煤进厂，纯碱和中间品留在厂里，出来的是玻璃。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const OUT: BlockPos = BlockPos::new(1, 2, 9);

/// 排好设备，按占到的大小围一座排风达标的厂房。
fn open(rows: &[&str]) -> Hall {
    let mut hall = Hall::open(None);
    let far = hall.line_up(rows);
    // 进出料口开在西墙上，厂房要比 z=9 深。
    let far = BlockPos::new(48, far.y + 2, far.z.max(14) + 2);
    hall.shell(far, &["plant_wall", "plant_column"]);
    hall.put(IN, "port_item_in");
    hall.put(OUT, "port_item_out");
    for z in [7, 11, 15] {
        hall.put(BlockPos::new(48, 2, z), "port_energy_t4");
        hall.put(BlockPos::new(49, 2, z), "cable_t4");
        hall.put(BlockPos::new(50, 2, z), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_glass");
    for x in 2..far.x {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
    }
    hall.run(20_000);
    hall
}

fn stock(hall: &mut Hall, goods: &[(&str, u32)]) {
    for &(key, n) in goods {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, n);
        let took = hall.state.industry.with_machine(IN, load).unwrap();
        assert_eq!(took, n, "{key} 放不进去");
    }
}

/// 车间：纯碱窑吃 2 石灰岩 1 煤出 4 纯碱，小熔窑吃 6 细沙 1 纯碱 1 煤出 8 玻璃。
#[test]
fn the_workshop_makes_glass_from_its_own_soda() {
    let mut hall = open(&["glass_soda_kiln_t3+plant_loader+glass_pot_kiln_t3+plant_control"]);
    stock(&mut hall, &[("limestone", 2), ("coal", 2), ("sand", 6)]);
    hall.run(60_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(OUT, "glass"), 8, "{view:?}");
    assert_eq!(hall.output(OUT, "soda_ash"), 0, "纯碱留在厂里");
}

/// 浮法线：12 细沙加 2 纯碱、2 石灰岩配成 20 份料，一路做成 20 块玻璃。
/// 纯碱窑另吃 2 石灰岩 1 煤出 4 纯碱（用掉 2 份），熔窑烧 2 煤。
#[test]
fn the_float_line_turns_twelve_sand_into_twenty_glass() {
    let rows = [
        "plant_control+plant_power+plant_loader+glass_batcher_t4+glass_melter_t4+glass_float_bath_t4",
        "plant_control+plant_power+glass_lehr_t4+glass_cutter_t4+plant_loader+glass_temperer_t4",
        "glass_soda_kiln_t3+plant_loader",
    ];
    let mut hall = open(&rows);
    // 分批进料：纯碱窑和配料塔都要石灰岩，一次全放进去会被先开工的纯碱窑吃光。
    stock(&mut hall, &[("limestone", 2), ("coal", 1)]);
    hall.run(20_000);
    stock(&mut hall, &[("sand", 12), ("limestone", 2)]);
    hall.run(20_000);
    stock(&mut hall, &[("coal", 2)]);
    hall.run(80_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(OUT, "glass"), 20, "{view:?}");
    for key in ["glass_batch", "glass_gob", "glass_sheet", "glass_blank"] {
        assert_eq!(hall.output(OUT, key), 0, "{key} 留在厂里");
    }
}
