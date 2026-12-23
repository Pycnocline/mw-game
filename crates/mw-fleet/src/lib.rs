//! 车队：把世界里相连的方块变成载具，停稳后再放回去。
//!
//! 方块存在 `mw-space-store` 的附着空间里，物理交给 `mw-vehicle`，本包把两边对上：
//! 哪种方块多重、多耐撞、是什么部件，哪些方块算同一辆，撞碎和断开后两边一起改。
//! 不认识玩家、画面和存档文件，宿主负责接线。
//!
//! # 约定
//!
//! - 空间表 [`Spaces`] 由宿主持有，大环等别的空间也在里面；本包只动自己记过的空间。
//! - 车头由出发时的 [`Heading`] 决定，方块在空间里的坐标不转。
//! - [`Fleet::step`] 只看游戏时间，每秒 60 步。落后太多时丢掉多余的步数，不会越追越慢。
//! - 载具周围有区块没加载时冻结在原地，加载后原样继续。
//! - 联机时客户端不调用 [`Fleet::step`]，由 [`Playback`] 照服务端给的姿态摆放；
//!   自己开的那辆先在本机用同一套物理走，再和服务端对齐。
//! - 天然方块不会被带走，停在草地上的车不会把山一起开走。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod bodies;
mod catalog;
mod catch;
mod deploy;
mod dock;
mod edit;
mod fleet;
mod gather;
mod gauge;
mod ground;
mod guess;
mod heading;
mod helm;
mod launch;
mod lead;
mod loose;
mod mirror;
mod motor;
mod moving;
mod note;
mod park;
mod pocket;
mod run;
mod seen;
mod slip;

pub use bodies::orphans;
pub use catalog::{
    Catalog, BURNER, CORE, ENGINE, ENVELOPE, FIN, GYRO, MOTOR, PROPELLER, ROTOR, WHEEL, WING,
};
pub use catch::catches;
pub use deploy::Kit;
pub use dock::{Docked, Mouth, Trade};
pub use fleet::{Fleet, Lost};
pub use gather::{Stop, MOST};
pub use gauge::Gauge;
pub use heading::Heading;
pub use helm::{coarse, HelmAsk, HelmTell, MOST_TURNS};
pub use lead::Scene;
pub use loose::LOOSE_MOST;
pub use mirror::Playback;
pub use moving::{Gear, Moving};
pub use note::{decode_note, VehicleNote, NOTE_VERSION};
pub use park::{Cleared, Parked, Stuck};
pub use pocket::{pocket, pocketed, PINNED};
pub use run::Outcome;
pub use seen::{DeckEdit, VehicleAsk, VehicleBlocks, VehicleFrame, VehicleView};
// 宿主接线要用到的上下游类型。
pub use mw_physics::{FrameSample, GravitySample, PhysicsError, UniformGravity};
pub use mw_space_store::{Moved, Place, SpaceKey, Spaces};
pub use mw_vehicle::{Controls, DeckContactReport, OriginAndCenter, RingDeck, Status, Tune};
