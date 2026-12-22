//! 钢铁厂端到端：煤和铁矿进厂，铁水、钢水、焦炭都留在厂里接着用，出来的是钢板、炉渣、煤气和温水。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(6, 3, 5);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const OXYGEN: BlockPos = BlockPos::new(1, 2, 5);
const WATER: BlockPos = BlockPos::new(1, 2, 7);
const OUT: BlockPos = BlockPos::new(11, 2, 3);
const GAS: BlockPos = BlockPos::new(11, 2, 5);
const WARM: BlockPos = BlockPos::new(11, 2, 7);

const DEVICES: [&str; 5] = [
    "steel_coke_oven_t3",
    "steel_blast_furnace_t3",
    "steel_converter_t3",
    "steel_strand_caster_t3",
    "steel_rolling_mill_t3",
];

/// 内部 9×3×7 共 189 格，要 1 台排风扇。
fn build(hall: &mut Hall) {
    hall.shell(BlockPos::new(11, 5, 9), &["plant_siding", "plant_truss"]);
    hall.put(IN, "port_item_in");
    hall.put(OXYGEN, "port_fluid_in_t1");
    hall.put(WATER, "port_fluid_in_t1");
    hall.put(OUT, "port_item_out");
    hall.put(GAS, "port_fluid_out_t1");
    hall.put(WARM, "port_fluid_out_t1");
    hall.put(BlockPos::new(11, 2, 2), "port_energy_t3");
    hall.put(BlockPos::new(12, 2, 2), "cable_t3");
    hall.put(BlockPos::new(13, 2, 2), "creative_source");
    hall.put(TERMINAL, "plant_terminal_steel");
    for (x, device) in (3..).zip(DEVICES) {
        hall.put(BlockPos::new(x, 2, 4), device);
    }
    hall.flush();
}

fn stock(hall: &mut Hall) {
    let (coal, ore) = (hall.item("coal"), hall.item("iron_ore"));
    let load = |m: &mut Machine| m.input.insert(coal, 8) + m.input.insert(ore, 18);
    assert_eq!(hall.state.industry.with_machine(IN, load), Some(26));
    for (at, key, ml) in [(OXYGEN, "oxygen", 900), (WATER, "water", 1800)] {
        let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
        let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
        assert_eq!(hall.state.industry.with_machine(at, fill), Some(Ok(ml)));
    }
}

/// 两个流体出料口里各种流体的总量。
fn fluids(hall: &Hall, key: &str) -> u32 {
    let id = hall.state.industry.shop.fluid_id(key).unwrap();
    let read = |m: &Machine| {
        let tank = m.tanks_out[0].read().unwrap();
        tank.contents().filter(|c| c.0 == id).map_or(0, |c| c.1)
    };
    let one = |at| hall.state.industry.read_machine(at, read).unwrap();
    one(GAS) + one(WARM)
}

/// 8 煤炼 2 批成 6 焦；18 矿配 6 焦炼 3 批成 1800 毫升铁水、6 渣；吹 900 毫升氧成 1800 毫升钢水；
/// 浇 6 批成 18 锭，用水 1800 毫升；轧 6 批成 24 张钢板。煤气 2×200 + 3×400 = 1600 毫升。
#[test]
fn ore_and_coal_become_plates_and_gas() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    hall.run(100);
    stock(&mut hall);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let missing = format!("{:?}", view.missing);
    assert!(missing.contains("Exhaust"), "{view:?}");
    // 没有排风不开工，料留在库里。
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.busy, view.stall), (0, Some(Stall::Conditions)));

    hall.put(BlockPos::new(5, 5, 5), "plant_exhaust");
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (5, 0), "{view:?}");
    let made = |key: &str| hall.output(OUT, key);
    assert_eq!((made("plate_steel"), made("slag")), (24, 6), "{view:?}");
    assert_eq!((made("ingot_steel"), made("coke")), (0, 0));
    assert_eq!(fluids(&hall, "light_gas"), 1600);
    assert_eq!(fluids(&hall, "warm_water"), 1800);
}
