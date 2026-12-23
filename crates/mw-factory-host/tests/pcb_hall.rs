//! 电路板厂端到端：铜板、树脂板这些进厂，中间的板子都留在厂里接着做，出来的只有控制板和主板。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const OUT: BlockPos = BlockPos::new(1, 2, 9);
const ACID: BlockPos = BlockPos::new(1, 2, 5);
const TIN: BlockPos = BlockPos::new(1, 2, 7);

/// 北段四道工序，工位挨着排，配一套上下料台、控制柜和配电柜。
const BOARDS: &str = "pcb_foil_mill_t4+pcb_press_t4+pcb_drill_t4+pcb_etcher_t4+pcb_etcher_t4\
    +plant_loader+plant_control+plant_power";
/// 南段：阻焊到检测。五个工位要两台控制柜。
const FINISH: &str = "pcb_printer_t4+pcb_mounter_t4+pcb_reflow_t4+pcb_reflow_t4+pcb_tester_t4\
    +plant_loader+plant_control+plant_control+plant_power";
/// 贴芯片和测主板的两台，合用一台控制柜。
const SECOND: &str = "pcb_mounter_t5+pcb_tester_t5+plant_control";

/// 排好设备，按占到的大小围一座洁净、排风都达标的厂房，并灌好硫液和锡。
fn open(extra: &[&str]) -> Hall {
    let mut hall = Hall::open(None);
    let far = hall.line_up(&[&[BOARDS, FINISH][..], extra].concat());
    let far = BlockPos::new(48, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_wall", "plant_column"]);
    hall.put(IN, "port_item_in");
    hall.put(OUT, "port_item_out");
    hall.put(ACID, "port_fluid_in_t1");
    hall.put(TIN, "port_fluid_in_t1");
    for z in [7, 11, 15] {
        hall.put(BlockPos::new(48, 2, z), "port_energy_t5");
        hall.put(BlockPos::new(49, 2, z), "cable_t5");
        hall.put(BlockPos::new(50, 2, z), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_pcb");
    for x in 2..far.x {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
        for z in 3..far.z {
            hall.put(BlockPos::new(x, far.y, z), "plant_filter_t1");
        }
    }
    hall.flush();
    for (port, name) in [(ACID, "sulfur_solution"), (TIN, "molten_tin")] {
        let fluid = hall.state.industry.shop.fluid_id(name).unwrap();
        let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, 1_800);
        assert_eq!(
            hall.state.industry.with_machine(port, fill),
            Some(Ok(1_800))
        );
    }
    hall.run(20_000);
    hall
}

/// 往进料口放料；一次放不下就等它收走再放。
fn stock(hall: &mut Hall, goods: &[(&str, u32)]) {
    for &(key, n) in goods {
        let item = hall.item(key);
        let mut left = n;
        for _ in 0..100 {
            let some = left.min(16);
            let load = |m: &mut Machine| m.input.insert(item, some);
            left -= hall.state.industry.with_machine(IN, load).unwrap();
            if left == 0 {
                break;
            }
            hall.run(500);
        }
        assert_eq!(left, 0, "{key} 放不进去");
    }
}

/// 铜板 8 块压成 32 张铜箔，够压 16 张基板，一路出 16 块控制板；没有铜厂也做得出来。
#[test]
fn copper_plate_is_enough_without_a_copper_plant() {
    let mut hall = open(&[]);
    stock(
        &mut hall,
        &[
            ("copper_plate", 8),
            ("plate_resin", 16),
            ("powder_resin", 4),
            ("wire", 32),
        ],
    );
    hall.run(300_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.devices, 10, "{view:?}");
    assert_eq!(hall.output(OUT, "control_board_t3"), 16, "{view:?}");
    for key in ["pcb_laminate", "pcb_soldered", "copper_foil"] {
        assert_eq!(hall.output(OUT, key), 0, "{key}");
    }
}

/// 加上贴芯片和测主板两台，焊好的板分给两条路，芯片用完正好出 16 块主板。
#[test]
fn the_second_pass_makes_main_boards_from_chips() {
    let mut hall = open(&[SECOND]);
    stock(
        &mut hall,
        &[
            ("copper_foil", 64),
            ("plate_resin", 32),
            ("powder_resin", 8),
            ("wire", 64),
            ("ic_g2", 8),
            ("plate_titanium", 4),
        ],
    );
    hall.run(400_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.devices, 12, "{view:?}");
    let [control, main] = ["control_board_t3", "control_board_t5"].map(|k| hall.output(OUT, k));
    assert_eq!(main, 16, "{control} {view:?}");
    assert_eq!(control, 24, "{view:?}");
}
