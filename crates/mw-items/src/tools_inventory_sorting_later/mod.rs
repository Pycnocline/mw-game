//! 背包整理后期规则：整理方案、批量移动键、同类压缩与解压、合成格旋转、
//! 拖拽均分与合并拾取、滚轮逐个移动。纯逻辑、整数运算，同样输入得到同样结果；
//! 所有操作都不动已锁槽位（`locked` 为被锁的格下标）。
//! 方案在 `profiles`，移动与拖拽在 `moves`，压缩与旋转在 `compress`。

mod compress;
mod moves;
mod profiles;

pub use compress::*;
pub use moves::*;
pub use profiles::*;
