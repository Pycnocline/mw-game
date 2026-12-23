//! 搭一间洁净厂房：过滤、排风、电和出入口都齐，设备按行排开；晶圆、封装和光伏厂的测试共用。

use mw_machine::Machine;
use mw_world::BlockPos;

use crate::hall_kit::Hall;

pub const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
pub const IN: BlockPos = BlockPos::new(1, 2, 3);

/// 东墙上的出料口。
pub fn out(far: BlockPos) -> BlockPos {
    BlockPos::new(far.x, 2, 3)
}

/// 设备都是工位加柜子，一行排不下就换行；四面各留一格过道，顶上每 24 格一只过滤单元，
/// 隔开放 6 台排风扇。流体口从 z=4 起沿西墙排开，东墙接三路电。返回外壳最远一格。
pub fn build(hall: &mut Hall, terminal: &str, fluids: &[&str], devices: &[&str]) -> BlockPos {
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

pub fn load(hall: &mut Hall, goods: &[(&str, u32)], fluids: &[(&str, u32)]) {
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
