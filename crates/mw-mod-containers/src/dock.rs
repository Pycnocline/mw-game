//! 对接口：两个口对上以后，发货口里的东西整批送进收货口。单机与服务端只经 [`step_docks`] 走同一套规则。
//!
//! 哪两个口对上由宿主给出（载具停在站台边，见 `mw-fleet` 的 `docked`），本模块不管位置和朝向之外的事。
//! 口本身是 9 格容器，管线、漏斗和箱子窗口都照普通箱子对待它。

use crate::hopper::{room, HopperWorld, Port};
use mw_items::ItemRegistry;

/// 对接口的格数。
pub const DOCK_SLOTS: usize = 9;
/// 每对口一个搬运周期（[`crate::hopper::HOPPER_PERIOD_MS`]）最多送几件。
pub const DOCK_BATCH: u32 = 16;
/// 发货口。
pub const DOCK_OUT: &str = "base:dock_out";
/// 收货口。
pub const DOCK_IN: &str = "base:dock_in";

/// 一个对接口朝哪边、是发货还是收货。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    /// 口朝着的方向。
    pub toward: [i32; 3],
    /// 发货口为真，收货口为假。
    pub sends: bool,
}

/// 方块名对应的对接口；不是对接口返回 `None`。
#[must_use]
pub fn dock(name: &str) -> Option<Dock> {
    let (sends, way) = match (name.strip_prefix(DOCK_OUT), name.strip_prefix(DOCK_IN)) {
        (Some(way), _) => (true, way),
        (_, Some(way)) => (false, way),
        _ => return None,
    };
    let toward = match way {
        "" => [0, 0, -1],
        ":east" => [1, 0, 0],
        ":south" => [0, 0, 1],
        ":west" => [-1, 0, 0],
        _ => return None,
    };
    Some(Dock { toward, sends })
}

/// 让对上的口各送一批，返回是否搬动过东西。`links` 是（发货口，收货口）。
pub fn step_docks(
    world: &mut dyn HopperWorld,
    links: &[([i32; 3], [i32; 3])],
    items: &ItemRegistry,
) -> bool {
    let mut moved = false;
    for &(from, to) in links {
        let sends = |w: &dyn HopperWorld, p| w.block_name(p).and_then(dock).map(|d| d.sends);
        if sends(world, from) != Some(true) || sends(world, to) != Some(false) {
            continue;
        }
        // 两边各按自己的归属核对，上了锁的口不会被陌生的车搬空或塞满。
        if !world.allows(from, to) || !world.allows(to, from) {
            continue;
        }
        let (Some(mut a), Some(mut b)) = (world.slots(from), world.slots(to)) else {
            continue;
        };
        let mut left = DOCK_BATCH;
        for slot in &mut a {
            while let Some(stack) = slot.filter(|_| left > 0) {
                let Some(j) = room(&b, Port::Store, false, &stack, items) else {
                    break;
                };
                let had = b[j].map_or(0, |s| s.count);
                let n = (items.max_stack(stack.item) - had)
                    .min(stack.count)
                    .min(left);
                b[j] = Some(stack.with_count(had + n));
                *slot = (stack.count > n).then(|| stack.with_count(stack.count - n));
                left -= n;
            }
        }
        if left < DOCK_BATCH {
            world.set_slots(from, a);
            world.set_slots(to, b);
            moved = true;
        }
    }
    moved
}
