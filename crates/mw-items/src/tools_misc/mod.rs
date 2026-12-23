//! 工具与装备零散条目的规则：工匠戒指返料、生物探测器、盾牌格挡、安抚护符、
//! 光照与夜晚（荧光块、指示灯、营火、矿灯、夜视镜片、夜晚亮度选项、亮度提示、游荡者生成）、
//! 准星与耐久条与生物信息的显示规则、配方书签与速率、装饰奖励袋、遗物箱。
//!
//! 全部为整数运算，只依赖调用方传入的游戏时间（毫秒）和坐标，同样输入得到同样结果。

use mw_coord::Coord;

pub mod combat;
pub mod light;
pub mod stash;
pub mod ui;

/// 方块坐标。
pub type Pos = (Coord, Coord, Coord);

/// 两点距离的平方，用来做球形范围判定而不引入开方。
pub fn dist2(a: Pos, b: Pos) -> u64 {
    mw_coord::dist_sq([a.0, a.1, a.2], [b.0, b.1, b.2]) as u64
}
