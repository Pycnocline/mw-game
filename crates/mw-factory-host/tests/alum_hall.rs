//! 铝厂端到端：铝土矿、碱块、水和焦炭进厂，浆料、氧化铝、铝水和铝锭都留在厂里接着用，出来的是铝板和铝杆。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 5);
const OUT: BlockPos = BlockPos::new(1, 2, 9);

/// 三组挨着的工位：制氧化铝、一排四台电解槽、铸轧挤；每组各带自己的柜子。
const DEVICES: [&str; 3] = [
    "alum_digester_t4+alum_precipitator_t4+alum_calciner_t4+plant_loader+plant_control+plant_power",
    "alum_cell_t4+alum_cell_t4+alum_cell_t4+alum_cell_t4+plant_control+plant_power",
    "alum_caster_t4+alum_mill_t4+alum_press_t4+plant_loader+plant_control+plant_power",
];

/// 排好设备，按占到的大小围厂房；返回屋顶高度与进深。
fn build(hall: &mut Hall) -> BlockPos {
    let far = hall.line_up(&DEVICES);
    let far = BlockPos::new(48, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    hall.put(IN, "port_item_in");
    hall.put(WATER, "port_fluid_in_t1");
    hall.put(OUT, "port_item_out");
    // 四台电解槽一起开很费电，接三路。
    for z in [7, 11, 15] {
        hall.put(BlockPos::new(48, 2, z), "port_energy_t4");
        hall.put(BlockPos::new(49, 2, z), "cable_t4");
        hall.put(BlockPos::new(50, 2, z), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_alum");
    hall.flush();
    far
}

fn stock(hall: &mut Hall) {
    for (key, n) in [("ore_bauxite", 32), ("lye", 4), ("coke", 4)] {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, n);
        assert_eq!(hall.state.industry.with_machine(IN, load), Some(n), "{key}");
    }
    let water = hall.state.industry.shop.fluid_id("water").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(water, 1600);
    assert_eq!(
        hall.state.industry.with_machine(WATER, fill),
        Some(Ok(1600))
    );
}

/// 32 矿配 4 碱块、1600 毫升水溶 4 批成 32 浆；分解成 16 氢氧化铝，焙烧成 16 氧化铝；
/// 配 4 焦炭电解 4 批成 1600 毫升铝水，铸 16 锭；轧机一张锭出一张板，挤压机一张锭出两根杆。
#[test]
fn bauxite_becomes_plates_and_rods() {
    let mut hall = Hall::open(None);
    let far = build(&mut hall);
    // 厂房大，等它扫完。
    hall.run(5_000);
    stock(&mut hall);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let missing = format!("{:?}", view.missing);
    assert!(missing.contains("Exhaust"), "{view:?}");
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(
        (view.busy, view.stall),
        (0, Some(Stall::Conditions)),
        "{view:?}"
    );

    for x in 2..10 {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
    }
    hall.run(240_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (10, 0), "{view:?}");
    let plates = hall.output(OUT, "plate_aluminum");
    let rods = hall.output(OUT, "rod_aluminum");
    assert!(plates > 0 && rods > 0, "{plates} {rods}");
    assert_eq!(plates + rods / 2, 16, "{view:?}");
    assert_eq!(hall.output(OUT, "ingot_aluminum"), 0);
}
