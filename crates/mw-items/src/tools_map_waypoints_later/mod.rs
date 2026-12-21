//! 地图与路标后期组：底图视图切换、区块网格、区域名、路标管理与短码分享、
//! 地图册、遗物罗盘与地貌沙盘。纯逻辑、整数运算，同样输入得到同样结果；
//! 坐标为方块整数坐标，区块边长、地图册页大小等说明列没有给出的数值由调用方传入。

mod items;
mod share;
mod view;
mod waypoints;

pub use items::*;
pub use share::*;
pub use view::*;
pub use waypoints::*;
