//! 半导体厂和封装厂端到端：沙进厂出裸片，裸片和铜板进厂出成品芯片，中间的每一样都留在厂里。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);

/// 东墙上的出料口。
fn out(far: BlockPos) -> BlockPos {
    BlockPos::new(far.x, 2, 3)
}

/// 设备都是工位加柜子，一行排不下就换行；四面各留一格过道，顶上每 24 格一只过滤单元，
/// 隔开放 6 台排风扇。流体口从 z=4 起沿西墙排开，东墙接三路电。返回外壳最远一格。
fn build(hall: &mut Hall, terminal: &str, fluids: &[&str], devices: &[&str]) -> BlockPos {
    let far = hall.line_up(devices).offset([2, 1, 2]);
    hall.shell(far, &["cleanroom_panel"]);
    for x in (3..far.x).step_by(4) {
        for z in (3..far.z).step_by(6) {
            hall.put(BlockPos::new(x, far.y, z), "plant_filter_t3");
        }
    }
    for x in (5..).step_by(4).take(6) {
        hall.put(BlockPos::new(x, far.y, 5), "plant_exhaust");
    }
    hall.put(IN, "port_item_in");
    hall.put(out(far), "port_item_out");
    for z in (4..).take(fluids.len()) {
        hall.put(BlockPos::new(1, 2, z), "port_fluid_in_t1");
    }
    for y in [2, 4, 6] {
        hall.put(BlockPos::new(far.x, y, 5), "port_energy_t7");
        hall.put(BlockPos::new(far.x + 1, y, 5), "cable_t7");
        hall.put(BlockPos::new(far.x + 2, y, 5), "creative_source");
    }
    hall.put(TERMINAL, terminal);
    hall.flush();
    hall.run(100);
    far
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
        "crystal_puller_t5+wafer_saw_t5+wafer_cleaner_t5+wafer_cleaner_t5+plant_control+plant_power",
        "wafer_implanter_t5+wafer_implanter_t5+film_coater_t5+film_coater_t5+plant_control+plant_power",
        "wafer_stepper_t5+wafer_etcher_t5+wafer_etcher_t5+plant_control+plant_power",
    ];
    let fluids = [
        ("hydrogen", 600),
        ("distilled_water", 1200),
        ("oxygen", 200),
    ];
    let names = fluids.map(|f| f.0);
    let out = out(build(&mut hall, "plant_terminal_wafer", &names, &devices));
    // 先等净化到顶再投料，良率才是满的。
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.cleanliness), (11, 100), "{view:?}");
    load(&mut hall, &[("sand", 6)], &fluids);
    hall.run(240_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(out, "chip_g2"), 64, "{view:?}");
    for kept in [
        "boule_silicon",
        "wafer_blank",
        "wafer_clean",
        "wafer_doped",
        "wafer_filmed",
        "wafer_g2",
    ] {
        assert_eq!(hall.output(out, kept), 0, "{kept}");
    }
}

/// 2 张铜板冲 16 个引线框：二代 8 枚、三代 4 枚、四代 4 枚成品各用一个。
/// 焊锡 2×20 + 40 + 80 = 160 毫升；塑封 1 批用沙 1、石脑油 100。
#[test]
fn chips_become_packaged_parts() {
    let mut hall = Hall::open(None);
    let devices = [
        "frame_stamper_t5+die_bonder_t5+wire_bonder_t5+mold_press_t5+plant_control+plant_power",
        "trim_tester_t5+flip_bonder_t6+stack_bonder_t7+plant_control+plant_power",
    ];
    let fluids = [("molten_tin", 160), ("naphtha", 100)];
    let names = fluids.map(|f| f.0);
    let out = out(build(&mut hall, "plant_terminal_pack", &names, &devices));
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
    let made = ["ic_g2", "ic_g3", "ic_g4", "lead_frame", "ic_molded"].map(|k| hall.output(out, k));
    assert_eq!(made, [8, 4, 4, 0, 0], "{view:?}");
}

/// 清洗 4 片用 200 毫升纯水，出 200 毫升废水。没装出液口就直接排掉，不耽误清洗；装了就接得到。
#[test]
fn cleaning_water_drains_away_or_is_collected() {
    for collect in [false, true] {
        let mut hall = Hall::open(None);
        let devices = ["wafer_cleaner_t5+plant_control+plant_power"];
        let fluids = [("distilled_water", 400)];
        let far = build(
            &mut hall,
            "plant_terminal_wafer",
            &["distilled_water"],
            &devices,
        );
        let sewer = BlockPos::new(far.x, 2, 4);
        if collect {
            hall.put(sewer, "port_fluid_out_t1");
            hall.flush();
        }
        load(&mut hall, &[("wafer_blank", 8)], &fluids);
        hall.run(150_000);
        assert_eq!(hall.output(out(far), "wafer_clean"), 8, "{collect}");
        if collect {
            let waste = hall.state.industry.shop.fluid_id("waste_water").unwrap();
            let read = |m: &mut Machine| m.tanks_out[0].read().unwrap().contents();
            let got = hall.state.industry.with_machine(sewer, read);
            assert_eq!(got, Some(Some((waste, 400))));
        }
    }
}
