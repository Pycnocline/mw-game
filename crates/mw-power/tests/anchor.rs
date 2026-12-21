//! 零容量储能口只是设备接进电网的挂点（小型动力机、成形设备的能量口），存不了电，
//! 所以不能决定一段电网的电压档：先接上它，之后接的低档电源照常供电。

#[allow(dead_code)]
mod common;

use common::*;
use mw_power::*;

#[test]
fn a_zero_capacity_store_does_not_fix_the_segment_tier() {
    let mut spec = GridSpec {
        nodes: 2,
        links: vec![cable(0, 1, 2, 60)],
        ..Default::default()
    };
    // 二级挂点的接入序号早于一级电源。
    let mut anchor = store(1, 2, 1, 0, 0, ChargeMode::FreeOnly);
    anchor.port.seq = 0;
    spec.stores.push(anchor);
    spec.sources.push(free(0, 1, 4, 1, 1, 100));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    // 一级负载和接受到二级的负载都拿得到电。
    let mut motor = load(1, 1, 2, 1, 2);
    motor.min_tier = 0;
    let a = agreed(&grid, &[load(0, 1, 1, 1, 20), motor]);
    assert_eq!(granted(&a), [20, 2]);
}
