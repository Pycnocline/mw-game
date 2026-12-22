//! 把大环上的方块做成弯过的网格，给渲染器当作一个会动的格子来画。
//!
//! 方块按摊平后的格子算遮挡、环境遮蔽和光照，再把每个顶点弯到环上。摊平的格子首尾相接，
//! 所以先抄一份四周多出一圈的平地，光照和网格都在这份平地上算，接缝两侧
//! 看到的邻居与别处一样，不会留下亮缝。
//!
//! 相邻的面共用角点，弯过以后仍然严丝合缝。弯好的面按它在空间里的位置重新分到区块，
//! 剔除、影子和远近排序不用知道方块原来是平的。
//!
//! 离得远时换用合并过的粗网格，见 [`RingMesher::step`] 的 `level`。
//!
//! 本包只出网格，不碰图形设备，也不保管方块。法线写成
//! [`mw_scene::voxel::vertex::RING_FIRST`] 起的编号，准确方向由着色器按位置算。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod bend;
mod layer;
mod mesher;
mod mirror;

pub use mesher::{RingMesher, Update, STEPS};
