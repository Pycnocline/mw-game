//! 厂区规模的钢铁厂端到端：炼焦、热风、高炉四件、转炉、钢包炉、连铸两件和压板线，全是一件件的组件。
//! 煤气留在厂里烧热风，出厂的是钢板、炉渣和温水。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const OXYGEN: BlockPos = BlockPos::new(1, 2, 5);
const WATER: BlockPos = BlockPos::new(1, 2, 7);

/// 每行挨着放，一行一组，各带自己的柜子。
const DEVICES: [&str; 7] = [
    "works_slab_cutter+works_ladle_furnace+plant_control+plant_power",
    "works_slab_caster+works_converter+plant_control+plant_power",
    "works_skip_hoist+works_blast_furnace+plant_loader+plant_control+plant_power",
    "works_casting_house+works_dust_catcher+works_hot_stove+plant_control+plant_power",
    "works_coke_oven+works_coke_oven+works_coke_oven+plant_loader+plant_control+plant_power",
    "works_hot_stove+works_hot_stove+plant_control+plant_power",
    "mill_furnace+press_t5+mill_stand+mill_cooling+mill_coiler+plant_control+plant_power",
];

/// 四面和头顶各留一格；返回东墙。每 4000 格一台排风扇，电分六路进。
fn build(hall: &mut Hall) -> i32 {
    let far = hall.line_up(&DEVICES).offset([2, 1, 2]);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    let inside = (far.x - 2) * (far.y - 2) * (far.z - 2);
    let fans = (inside as u64).div_ceil(4_000) as usize;
    for (x, z) in (3..far.x)
        .step_by(3)
        .flat_map(|x| [4, 8, 12].map(|z| (x, z)))
        .take(fans)
    {
        hall.put(BlockPos::new(x, far.y, z), "plant_exhaust");
    }
    hall.put(IN, "port_item_in");
    hall.put(OXYGEN, "port_fluid_in_t1");
    hall.put(WATER, "port_fluid_in_t1");
    hall.put(BlockPos::new(far.x, 2, 3), "port_item_out");
    hall.put(BlockPos::new(far.x, 2, 5), "port_fluid_out_t1");
    hall.put(BlockPos::new(far.x, 2, 7), "port_fluid_out_t1");
    for z in [9, 11, 13, 15, 17, 19] {
        hall.put(BlockPos::new(far.x, 2, z), "port_energy_t5");
        hall.put(BlockPos::new(far.x + 1, 2, z), "cable_t5");
        hall.put(BlockPos::new(far.x + 2, 2, z), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_steel");
    hall.flush();
    far.x
}

/// 往进料口加料，加到放不下为止，返回放进多少。
fn feed(hall: &mut Hall, key: &str, n: u32) -> u32 {
    let id = hall.item(key);
    let put = |m: &mut Machine| m.input.insert(id, n);
    hall.state.industry.with_machine(IN, put).unwrap()
}

fn pour(hall: &mut Hall, at: BlockPos, key: &str, ml: u32) -> u32 {
    let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
    let filled = hall.state.industry.with_machine(at, fill).unwrap();
    filled.unwrap_or(0)
}

/// 64 煤炼 4 批成 52 焦、3200 煤气，三座热风炉先烧一批 2000 成 4800 热风；48 矿、12 焦、4800 热风成 5760 铁水、14 渣、
/// 1300 煤气，加上剩下的 1200 又够烧一批热风，再炼一炉。96 矿炼 2 炉，共 11520 铁水、28 渣。
/// 转炉一次 4800，吹 2 炉；9600 钢水浇 4 批成 96 锭；轧 4 批成 136 张钢板。
#[test]
fn the_works_burns_its_own_gas_to_heat_the_blast() {
    let mut hall = Hall::open(None);
    let east = build(&mut hall);
    let out = BlockPos::new(east, 2, 3);
    hall.run(3_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!(view.devices, 15, "{view:?}");

    let (mut coal, mut ore, mut oxygen, mut water) = (64, 96, 4_000, 9_600);
    let mut plates = 0;
    let mut slag = 0;
    // 摆开整条压板线后厂房长到一百多格，搬运的路远。
    for _ in 0..480 {
        coal -= feed(&mut hall, "coal", coal);
        ore -= feed(&mut hall, "iron_ore", ore);
        oxygen -= pour(&mut hall, OXYGEN, "oxygen", oxygen.min(500));
        water -= pour(&mut hall, WATER, "water", water.min(500));
        hall.run(1_000);
        // 出料口只放得下 64 件，边出边搬。
        for (key, made) in [("plate_steel", &mut plates), ("slag", &mut slag)] {
            let id = hall.item(key);
            let have = hall.output(out, key);
            let take = |m: &mut Machine| m.output.extract(id, have);
            hall.state.industry.with_machine(out, take);
            *made += have;
        }
    }
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((coal, ore, oxygen, water), (0, 0, 0, 0), "{view:?}");
    assert_eq!((plates, slag), (136, 28), "{view:?}");
    assert_eq!(view.busy, 0, "{view:?}");
    assert!(matches!(view.stall, Some(Stall::Input(_))), "{view:?}");
}
