//! 地上跑的。
use super::kit::*;
use super::Plan;

/// 轮子挂在车厢两侧。
pub fn car() -> Plan {
    let mut p = Plan::default();
    p.fill([-2, 1, -5], [2, 1, 5], IRON);
    p.fill([-1, 1, -3], [1, 1, 4], PLANK);
    for z in [-4, 4] {
        p.both([3, 1, z], [3, 1, z], IRON);
        p.both([3, 0, z], [3, 0, z], WHEEL);
    }
    p.fill([-2, 2, -5], [2, 2, -3], TRIM);
    p.fill([-1, 2, -4], [1, 2, -4], ENGINE);
    p.fill([-1, 2, -2], [1, 2, -2], TRIM);
    p.fill([-1, 3, -2], [1, 4, -2], GLASS);
    for z in [-2, 2] {
        p.both([2, 2, z], [2, 4, z], TRIM);
    }
    p.fill([-2, 5, -2], [2, 5, 2], TRIM);
    p.both([2, 2, 3], [2, 2, 5], PLANK);
    p.fill([-1, 2, 5], [1, 2, 5], PLANK);
    p.put([0, 2, 0], CORE);
    p
}

/// 前面驾驶室，后面带围板的货斗，三对轮子。
pub fn truck() -> Plan {
    let mut p = Plan::default();
    p.fill([-2, 1, -7], [2, 1, 7], IRON);
    p.fill([-1, 1, -2], [1, 1, 6], PLANK);
    for z in [-5, 3, 6] {
        p.both([3, 1, z], [3, 1, z], IRON);
        p.both([3, 0, z], [3, 0, z], WHEEL);
    }
    // 车头和发动机。
    p.fill([-2, 2, -7], [2, 2, -6], TRIM);
    p.fill([-1, 2, -6], [1, 2, -6], ENGINE);
    // 驾驶室。
    p.fill([-2, 2, -5], [2, 2, -5], TRIM);
    p.fill([-1, 3, -5], [1, 4, -5], GLASS);
    p.both([2, 3, -5], [2, 4, -5], TRIM);
    p.fill([-2, 2, -2], [2, 4, -2], TRIM);
    p.fill([-1, 4, -2], [1, 4, -2], GLASS);
    p.fill([-2, 5, -5], [2, 5, -2], TRIM);
    p.put([0, 2, -3], CORE);
    // 货斗。
    p.both([2, 2, -1], [2, 3, 7], PLANK);
    p.fill([-1, 2, 7], [1, 3, 7], PLANK);
    p
}

/// 短车身，前面一块推铲，后面一根起重臂。推铲和吊臂目前只是外形。
pub fn digger() -> Plan {
    let mut p = Plan::default();
    p.fill([-2, 1, -4], [2, 1, 5], IRON);
    for z in [-3, 1, 5] {
        p.both([3, 1, z], [3, 1, z], IRON);
        p.both([3, 0, z], [3, 0, z], WHEEL);
    }
    // 推铲和两根推杆。
    p.both([2, 1, -6], [2, 1, -5], IRON);
    p.fill([-4, 1, -7], [4, 2, -7], IRON);
    p.both([4, 1, -8], [4, 2, -8], TRIM);
    // 发动机舱。
    p.fill([-2, 2, -4], [2, 2, -3], TRIM);
    p.fill([-1, 2, -3], [1, 2, -3], ENGINE);
    // 驾驶室。
    p.fill([-1, 2, -2], [1, 2, -2], TRIM);
    p.fill([-1, 3, -2], [1, 4, -2], GLASS);
    for z in [-2, 1] {
        p.both([2, 2, z], [2, 4, z], TRIM);
    }
    p.fill([-2, 5, -2], [2, 5, 1], TRIM);
    p.put([0, 2, 0], CORE);
    // 立柱、吊臂和吊钩，配重压在车尾。
    p.fill([-1, 2, 4], [1, 3, 5], IRON);
    p.fill([0, 4, 4], [0, 7, 4], IRON);
    p.fill([0, 8, 4], [0, 8, 10], TRIM);
    p.fill([0, 6, 10], [0, 7, 10], TRIM);
    p
}
