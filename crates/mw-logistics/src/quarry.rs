//! 采石机往哪挖：正下方五格见方、三十二层，从上到下一格一格地过。
//!
//! 采石机在运行集里是一台不从身后取货的机械臂（[`crate::conveyor::Cell::digs`]），
//! 挖到的东西照机械臂的规矩放到身前。挖哪些方块、挖出什么由调用方决定。

/// 两次下挖之间的游戏毫秒数（待平衡）。
pub const DIG_MS: u64 = 2000;
/// 边长，格。
pub const SIDE: u32 = 5;
/// 往下几层。
pub const DEPTH: u32 = 32;

/// 第 `index` 格相对采石机的位置；挖完返回 `None`。
pub fn offset(index: u32) -> Option<[i32; 3]> {
    let layer = SIDE * SIDE;
    (index < layer * DEPTH).then(|| {
        let half = (SIDE / 2) as i32;
        let x = (index % SIDE) as i32 - half;
        let z = (index % layer / SIDE) as i32 - half;
        [x, -1 - (index / layer) as i32, z]
    })
}
