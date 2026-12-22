//! 半导体厂和封装厂端到端：沙进厂出裸片，裸片和铜板进厂出成品芯片，中间的每一样都留在厂里。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(3, 2, 7);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const OUT: BlockPos = BlockPos::new(13, 2, 3);

/// 内部 11×4×7 共 308 格，装满过滤和一台排风扇；流体口从 z=4 起沿西墙排开。
fn build(hall: &mut Hall, terminal: &str, fluids: &[&str], devices: &[&str]) {
    hall.shell(BlockPos::new(13, 6, 9), &["cleanroom_panel"]);
    for x in [4, 6, 8] {
        hall.put(BlockPos::new(x, 6, 5), "plant_filter_t3");
    }
    hall.put(BlockPos::new(10, 6, 5), "plant_exhaust");
    hall.put(IN, "port_item_in");
    hall.put(OUT, "port_item_out");
    for z in (4..).take(fluids.len()) {
        hall.put(BlockPos::new(1, 2, z), "port_fluid_in_t1");
    }
    hall.put(BlockPos::new(13, 2, 5), "port_energy_t7");
    hall.put(BlockPos::new(14, 2, 5), "cable_t7");
    hall.put(BlockPos::new(15, 2, 5), "creative_source");
    hall.put(TERMINAL, terminal);
    for (x, device) in (3..).zip(devices) {
        hall.put(BlockPos::new(x, 2, 4), device);
    }
    hall.flush();
    hall.run(100);
}

fn load(hall: &mut Hall, goods: &[(&str, u32)], fluids: &[(&str, u32)]) {
    for &(key, count) in goods {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, count);
        assert_eq!(hall.state.industry.with_machine(IN, put), Some(count));
    }
    for (z, &(key, ml)) in (4..).zip(fluids) {
        let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
        let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
        let at = BlockPos::new(1, 2, z);
        assert_eq!(hall.state.industry.with_machine(at, fill), Some(Ok(ml)));
    }
}

/// 6 沙拉 2 根晶锭（氢 200）；切成 8 片；洗 2 批（水 400）；掺杂 4 批；镀膜 2 批（氧 200）；
/// 曝光 8 批（水 800）；刻蚀 8 批（氢 400），全程满洁净时每批 8 枚，共 64 枚。
#[test]
fn sand_becomes_chips() {
    let mut hall = Hall::open(None);
    let devices = [
        "crystal_puller_t5",
        "wafer_saw_t5",
        "wafer_cleaner_t5",
        "wafer_implanter_t5",
        "film_coater_t5",
        "wafer_stepper_t5",
        "wafer_etcher_t5",
    ];
    let fluids = [
        ("hydrogen", 600),
        ("distilled_water", 1200),
        ("oxygen", 200),
    ];
    let names = fluids.map(|f| f.0);
    build(&mut hall, "plant_terminal_wafer", &names, &devices);
    // 先等净化到顶再投料，良率才是满的。
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.cleanliness), (7, 100), "{view:?}");
    load(&mut hall, &[("sand", 6)], &fluids);
    hall.run(240_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(OUT, "chip_g2"), 64, "{view:?}");
    for kept in [
        "boule_silicon",
        "wafer_blank",
        "wafer_clean",
        "wafer_doped",
        "wafer_filmed",
        "wafer_g2",
    ] {
        assert_eq!(hall.output(OUT, kept), 0, "{kept}");
    }
}

/// 2 张铜板冲 16 个引线框：二代 8 枚、三代 4 枚、四代 4 枚成品各用一个。
/// 焊锡 2×20 + 40 + 80 = 160 毫升；塑封 1 批用沙 1、石脑油 100。
#[test]
fn chips_become_packaged_parts() {
    let mut hall = Hall::open(None);
    let devices = [
        "frame_stamper_t5",
        "die_bonder_t5",
        "wire_bonder_t5",
        "mold_press_t5",
        "trim_tester_t5",
        "flip_bonder_t6",
        "stack_bonder_t7",
    ];
    let fluids = [("molten_tin", 160), ("naphtha", 100)];
    let names = fluids.map(|f| f.0);
    build(&mut hall, "plant_terminal_pack", &names, &devices);
    hall.run(120_000);
    let goods = [
        ("copper_plate", 2),
        ("chip_g2", 8),
        ("chip_g3", 4),
        ("chip_g4", 8),
        ("wire", 2),
        ("sand", 1),
    ];
    load(&mut hall, &goods, &fluids);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let made = ["ic_g2", "ic_g3", "ic_g4", "lead_frame", "ic_molded"].map(|k| hall.output(OUT, k));
    assert_eq!(made, [8, 4, 4, 0, 0], "{view:?}");
}
