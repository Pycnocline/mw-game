//! 工具与装备零散条目（后期组 2）的规则：框架覆面与框架槌、靶块、计步器、掉落收集器、砍刀、扳手、
//! 日照与月相传感器、改装台与精密改装套件、熟练度奖励与进度，以及生成区域覆盖层、档位阶梯图、
//! 工艺流程图、配方一键填充、用途查询、物品标签与掉落查询这些只读界面数据的规则。
//!
//! 全部为整数运算，只依赖调用方传入的游戏时间（毫秒）与坐标，同样输入得到同样结果。
//! 方块登记、界面与接线由接线层完成，本模块只给出可测的规则接口。

pub mod frame_tool;
pub mod gadgets;
pub mod lookup;
pub mod mastery;
pub mod modbench;
pub mod overlay;
pub mod sensors;
pub mod wrench;

pub use crate::tools_misc::{dist2, Pos};

/// 坐标轴。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// 东西方向。
    X,
    /// 竖直方向。
    Y,
    /// 南北方向。
    Z,
}
