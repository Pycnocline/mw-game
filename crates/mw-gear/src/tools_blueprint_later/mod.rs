//! 蓝图规则：文本蓝图、选区扫描、蓝图册、旋转翻转平移、材料清单。蓝图直接建成实物，不做半透明投影。
//!
//! 全部为整数运算，不依赖时间；同样输入得到同样结果。坐标 `[x, y, z]`，y 向上；
//! 朝向 0 北、1 东、2 南、3 西。暂定数值见分片 README。

mod book;
mod materials;
mod model;
mod transform;

pub use book::{BlueprintBook, BookError, SaveMode, BOOK_CAPACITY};
pub use materials::{material_rows, purchase_list, shortfall, status_of, CellStatus, MaterialRow};
pub use model::{Blueprint, BlueprintError, Selection, FORMAT_VERSION};
pub use transform::{Placed, Transform};
