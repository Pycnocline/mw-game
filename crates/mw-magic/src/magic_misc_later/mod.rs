//! 零散条目（后续批）：包裹与自动合成、护符与收纳袋、刻印与棒头、合金与发电机、
//! 谐罐标签与同频谐罐、谐质镜、读数口、调谐件与复制模板。
//! 数值只取登记册说明列（均为“提议”）；纯整数，时间由宿主传入。

mod gear;
mod gear_bags;
mod network;
mod parcel;

pub use gear::*;
pub use gear_bags::*;
pub use network::*;
pub use parcel::*;
