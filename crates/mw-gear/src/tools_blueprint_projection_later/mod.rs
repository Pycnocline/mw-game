//! 蓝图与投影规则：文本蓝图、选区扫描、蓝图册、旋转翻转平移、材料清单、层切换、卸载与显示设置。
//!
//! 全部为整数运算，不依赖时间；同样输入得到同样结果。坐标 `[x, y, z]`，y 向上；
//! 朝向 0 北、1 东、2 南、3 西。暂定数值（显隐默认透明度等）见分片 README。

mod book;
mod model;
mod transform;
mod view;

pub use book::{BlueprintBook, BookError, SaveMode, BOOK_CAPACITY};
pub use model::{Blueprint, BlueprintError, Selection, FORMAT_VERSION};
pub use transform::{Placed, Transform};
pub use view::{
    material_rows, purchase_list, shortfall, status_of, CellStatus, Display, LayerMode,
    LoadedRecord, MaterialRow, ProjectionMarker, ProjectionSlot, ViewState,
};
