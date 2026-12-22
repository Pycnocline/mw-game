//! 联机时工程单位借生物分区同步广播位置，这里约定它们的种类名和施工标记。
//!
//! 单位没有朝向，朝向字段改作标记：为零是赶路或待命，不为零是正在施工。

/// 飞行机的种类名。
pub const DRONE_KIND: &str = "base:crew_drone";
/// 地面工程车的种类名。
pub const TRUCK_KIND: &str = "base:crew_truck";

const WORKING: i32 = 1;

/// 写进朝向字段的施工标记。
pub fn working_mark(working: bool) -> i32 {
    if working {
        WORKING
    } else {
        0
    }
}

/// 从朝向字段读出是否正在施工。
pub fn is_working(mark: i32) -> bool {
    mark == WORKING
}
