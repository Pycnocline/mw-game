//! 汽车厂端到端：钢板、橡胶板、控制板这些进厂，车身段和部件都留在厂里接着用，出来的只有整车。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const OUT: BlockPos = BlockPos::new(1, 2, 9);

/// 要吊料的一组：三个工位，加上下料台、控制柜和配电柜。
macro_rules! fed {
    ($station:literal) => {
        concat!(
            $station,
            "+",
            $station,
            "+",
            $station,
            "+plant_loader+plant_control+plant_power"
        )
    };
}

/// 只要电和控制的一组：两个工位，加控制柜和配电柜。
macro_rules! wired {
    ($station:literal) => {
        concat!($station, "+", $station, "+plant_control+plant_power")
    };
}

/// 出部件和车身段的七组，一共十六个工位。
const SHOP: [&str; 7] = [
    fed!("car_press_t4"),
    fed!("car_welder_t4"),
    wired!("car_sprayer_t4"),
    wired!("car_oven_t4"),
    wired!("car_engine_line_t4"),
    wired!("car_tyre_press_t4"),
    wired!("car_dash_line_t4"),
];
const CAR: &str = fed!("car_final_t4");
const TRUCK: &str = fed!("truck_final_t4");
const DIGGER: &str = fed!("digger_final_t4");

/// 排好设备，按占到的大小围一座洁净、排风都达标的厂房。
fn open(lines: &[&str]) -> Hall {
    let mut hall = Hall::open(None);
    let far = hall.line_up(&[&SHOP[..], lines].concat());
    let far = BlockPos::new(48, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_wall", "plant_column"]);
    hall.put(IN, "port_item_in");
    hall.put(OUT, "port_item_out");
    // 满载用电比一路能送的多，接四路。
    for z in [7, 11, 15, 19] {
        hall.put(BlockPos::new(48, 2, z), "port_energy_t5");
        hall.put(BlockPos::new(49, 2, z), "cable_t5");
        hall.put(BlockPos::new(50, 2, z), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_car");
    for x in 2..far.x {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
        for z in 3..far.z {
            hall.put(BlockPos::new(x, far.y, z), "plant_filter_t1");
        }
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

/// 一辆小车要 15 段车身：烘干段一批 8 段，得做 16 段，用 32 块冲压件（32 钢板）和 4 份涂料。
/// 四只轮子 4 橡胶板、2 钢板；驾驶舱一块控制板、一个电池组、2 塑料板；玻璃 6 块。
/// 没有发动机的料，总装线停着；送进三台手工做的发动机，车才下线。
#[test]
fn the_line_waits_for_the_missing_part_and_takes_a_hand_made_one() {
    let mut hall = open(&[CAR]);
    let goods = [
        ("plate_steel", 34),
        ("paint_white", 4),
        ("plate_rubber", 4),
        ("control_board_t3", 1),
        ("battery_pack_t1", 1),
        ("plate_plastic", 2),
        ("glass", 6),
    ];
    stock(&mut hall, &goods);
    hall.run(200_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (19, 0), "{view:?}");
    assert_eq!(hall.output(OUT, "vehicle_kit_car"), 0, "{view:?}");

    stock(&mut hall, &[("vehicle_engine", 3)]);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(OUT, "vehicle_kit_car"), 1, "{view:?}");
    // 部件和车身段都留在厂里，不出门。
    for key in ["body_painted", "vehicle_wheel", "vehicle_core"] {
        assert_eq!(hall.output(OUT, key), 0, "{key}");
    }
}

/// 三条总装线共用一套车身车间：料备足时，要料少的小车线不会一直抢在前面，三种车都能下线。
#[test]
fn three_lines_share_one_body_shop() {
    let mut hall = open(&[CAR, TRUCK, DIGGER]);
    // 冲压件每段 2 块；下面的料够 5 辆小车、2 辆卡车、2 辆工程车还有富余。
    let goods = [
        ("control_board_t3", 9),
        ("battery_pack_t1", 9),
        ("plate_plastic", 18),
        ("glass", 60),
        ("gear_brass", 27),
        ("copper_plate", 54),
        ("plate_rubber", 48),
        ("paint_white", 44),
        ("plate_steel", 352 + 108 + 24),
    ];
    stock(&mut hall, &goods);
    hall.run(400_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.devices, 25, "{view:?}");
    let made = ["car", "truck", "digger"].map(|id| {
        let kit = mw_vehicle_plan::item_of(id);
        hall.output(OUT, &kit)
    });
    assert!(made.iter().all(|&n| n > 0), "{made:?} {view:?}");
    assert_eq!(made.iter().sum::<u32>(), 9, "九套核心正好九辆：{made:?}");
}
