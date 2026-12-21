//! 展示与家具规则：展示架、工具架、告示板、地毯与桌椅、展示框、护甲架、画框、地图框。
//! 容器类（展示架、工具架）在 `racks`，贴墙与摆放类（展示框、护甲架、画框、地图框）在 `wall`，
//! 告示板与装饰件在 `decor`。纯逻辑、整数运算，不碰渲染；同样输入得到同样结果。

mod decor;
mod racks;
mod wall;

pub use decor::*;
pub use racks::*;
pub use wall::*;
