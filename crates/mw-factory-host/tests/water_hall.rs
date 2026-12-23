//! 净水厂端到端：废水进厂，沉淀、曝气、过滤后出纯水，污泥压成泥饼；芯片厂的清洗废水没接出液口就直接排掉。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const COKE: BlockPos = BlockPos::new(1, 2, 3);
const WASTE: BlockPos = BlockPos::new(1, 2, 5);
const OUT: BlockPos = BlockPos::new(1, 2, 9);
const PURE: BlockPos = BlockPos::new(1, 2, 7);

/// 围好厂房，摆上设备、口、排风和电；返回时还没有料。
fn build(hall: &mut Hall, rows: &[&str], terminal: &str) {
    let far = hall.line_up(rows);
    let far = BlockPos::new(48, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    hall.put(COKE, "port_item_in");
    hall.put(WASTE, "port_fluid_in_t1");
    hall.put(OUT, "port_item_out");
    for x in 2..10 {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
    }
    hall.put(BlockPos::new(48, 2, 7), "port_energy_t4");
    hall.put(BlockPos::new(49, 2, 7), "cable_t4");
    hall.put(BlockPos::new(50, 2, 7), "creative_source");
    hall.put(TERMINAL, terminal);
}

fn pour(hall: &mut Hall, key: &str, ml: u32) {
    let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
    let done = hall.state.industry.with_machine(WASTE, fill);
    assert_eq!(done, Some(Ok(ml)), "{key}");
}

fn drawn(hall: &mut Hall, at: BlockPos, key: &str) -> u32 {
    let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
    let read = |m: &mut Machine| {
        let tanks = m.tanks_out.iter().map(|t| t.read().unwrap().contents());
        let hits = tanks.flatten().filter(|c| c.0 == fluid);
        hits.map(|c| c.1).sum()
    };
    hall.state.industry.with_machine(at, read).unwrap()
}

/// 1600 毫升废水沉两批、曝两批，出 4 份污泥；过滤一批配 1 焦炭，出 1200 毫升纯水；4 份污泥压成 1 块泥饼。
#[test]
fn waste_water_becomes_pure_water_and_a_cake() {
    let mut hall = Hall::open(None);
    let rows = [
        "water_settler_t4+water_filter_t4+water_press_t4+plant_control+plant_power",
        "water_aerator_t4+water_aerator_t4+plant_control+plant_power",
    ];
    build(&mut hall, &rows, "plant_terminal_water");
    hall.put(PURE, "port_fluid_out_t1");
    hall.flush();
    hall.run(5_000);
    let coke = hall.item("coke");
    let load = |m: &mut Machine| m.input.insert(coke, 1);
    assert_eq!(hall.state.industry.with_machine(COKE, load), Some(1));
    pour(&mut hall, "waste_water", 1600);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (5, 0), "{view:?}");
    assert_eq!(drawn(&mut hall, PURE, "distilled_water"), 1200, "{view:?}");
    assert_eq!(hall.output(OUT, "sludge_cake"), 1, "{view:?}");
    assert_eq!(hall.output(OUT, "water_sludge"), 0);
}

/// 堆芯的惰性废液单独蒸：800 毫升收回 600 毫升纯水和 1 份污泥。厂里没有压滤机，污泥直接出门。
#[test]
fn reactor_waste_boils_down() {
    let mut hall = Hall::open(None);
    let rows = [
        "water_evaporator_t4+plant_control+plant_power",
        "water_aerator_t4+plant_control+plant_power",
    ];
    build(&mut hall, &rows, "plant_terminal_water");
    hall.put(PURE, "port_fluid_out_t1");
    hall.flush();
    hall.run(5_000);
    pour(&mut hall, "inert_waste_liquid", 800);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(drawn(&mut hall, PURE, "distilled_water"), 600, "{view:?}");
    assert_eq!(hall.output(OUT, "water_sludge"), 1);
}
