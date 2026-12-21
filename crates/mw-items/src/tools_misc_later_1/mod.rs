//! 工具与装备零散条目（后期组 1）的规则：背包变体（工作台背包、联线背包、命名、外观、拒收过滤）、
//! 延展杖（三档数量、轴向锁定、流体模式、撤销、对称）、伸缩臂与拉杆与点火口、精英词条与奖励等级、
//! 睡袋、饰品槽提示与解毒戒指、附近查找、框架形状方块与分层方块。
//!
//! 全部为整数运算，只依赖调用方传入的游戏时间（毫秒）与坐标，同样输入得到同样结果。
//! 方块登记、界面与接线由接线层完成，本模块只给出可测的规则接口。

pub mod affix;
pub mod bridge;
pub mod find;
pub mod frame;
pub mod gear;
pub mod pack;
pub mod signal;
pub mod wand;
pub mod wand_edit;

pub use crate::tools_misc::{dist2, Pos};
