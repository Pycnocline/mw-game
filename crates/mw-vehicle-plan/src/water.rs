//! 水上走的。
use super::kit::*;
use super::Plan;

/// 敞口船壳，船尾水下的螺旋桨和舵。
pub fn boat() -> Plan {
    let mut p = Plan::default();
    for z in -8i32..=7 {
        let wide = (z + 8).min(3);
        for x in -wide..=wide {
            let x: i32 = x;
            let edge = x.abs() == wide || z == 7;
            p.fill([x, 0, z], [x, if edge { 2 } else { 0 }, z], PLANK);
        }
    }
    for z in [0, 4] {
        p.both([2, 1, z], [2, 4, z], PLANK);
    }
    p.fill([-2, 5, 0], [2, 5, 4], TRIM);
    p.fill([-1, 1, 5], [1, 1, 6], ENGINE);
    p.fill([-2, 0, -2], [2, 0, 3], IRON);
    p.put([0, 0, 8], BLADE);
    p.put([0, 1, 8], PLANK);
    p.fill([0, 0, 9], [0, 1, 9], FIN);
    p.put([0, 1, 2], CORE);
    p
}
