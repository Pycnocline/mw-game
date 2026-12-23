//! 控制柜启停走统一的设置命令：联机服务端核对、暂存、落地都用这一条路，单机直接调同一个入口。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{switch_item, FactoryView};
use mw_mod_factory::{FactoryRead, FactoryStage, Kind};
use mw_runtime::action::Stage;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(28, 2, 2);
/// 三个五格宽的工位占 x=3..17，上下料台占 18..21，控制柜占 22、23，主格在右边一格。
const CABINET: BlockPos = BlockPos::new(23, 2, 3);
const STATION: BlockPos = BlockPos::new(5, 2, 3);

/// 一条焊装线，配套齐全，厂房围好。
fn open() -> Hall {
    let mut hall = Hall::open(None);
    let line = "car_welder_t4+car_welder_t4+car_welder_t4+plant_loader+plant_control+plant_power";
    let far = hall.line_up(&[line]);
    hall.shell(
        BlockPos::new(32, far.y + 2, far.z + 2),
        &["plant_wall", "plant_column"],
    );
    hall.put(TERMINAL, "plant_terminal_car");
    hall.run(5_000);
    hall
}

/// 服务端日志里的一条启停。
fn stage(pos: BlockPos, on: bool) -> FactoryStage {
    let item = switch_item(on);
    let mut bytes = vec![1, 1, 0, 0, 0, Kind::Configure.code()];
    for v in [pos.x, pos.y, pos.z] {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend((item.len() as u16).to_le_bytes());
    bytes.extend(item.as_bytes());
    bytes.extend(1u32.to_le_bytes());
    FactoryStage::decode(&bytes).unwrap()
}

#[test]
fn only_a_control_cabinet_takes_the_switch() {
    let mut hall = open();
    let view = FactoryView::new(&hall.state, 0);
    let ok = |p: BlockPos| view.configurable([p.x, p.y, p.z], &switch_item(false));
    assert!(ok(CABINET));
    assert!(!ok(STATION));
    assert!(!ok(TERMINAL));
    assert!(hall.state.apply_stage(&stage(STATION, false)).is_err());
}

#[test]
fn the_command_turns_the_line_off_and_on_again() {
    let mut hall = open();
    let on = |hall: &Hall| hall.state.plant_piece(CABINET).unwrap().on;
    assert_eq!(on(&hall), Some(true));
    for want in [false, true] {
        assert_eq!(hall.state.apply_stage(&stage(CABINET, want)), Ok(vec![1]));
        hall.run(1_000);
        assert_eq!(on(&hall), Some(want));
        let station = hall.state.plant_piece(STATION).unwrap();
        assert_eq!(station.off, usize::from(!want));
    }
}
