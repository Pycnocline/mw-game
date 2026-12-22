//! 库网在世界里的落点：把方块摆放翻译成 `mw-vault` 能算的布局，并保管盘架里的盘。
//!
//! 不含窗口、输入和存档文件格式；盘架状态编成字节，由调用方存取，见 [`Racks::save`]。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod bulk;
mod codec;
mod cuts;
mod nets;
mod providers;
mod racks;
mod role;
mod site;
mod spatial;
mod spatial_codec;
mod topology;
mod zones;

pub use codec::{decode_disk, encode_disk};
pub use nets::NetStock;
pub use providers::{Provider, Providers, CARD_SLOTS};
pub use racks::{Disk, Racks, SLOTS};
pub use role::{classify, role_of, Role};
pub use site::Site;
pub use spatial::{edge_of, Capsule, SpatialError};
pub use topology::RackList;
pub use zones::ZoneFacts;
