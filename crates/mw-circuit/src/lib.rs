//! 信号电路的方块与规则：把世界里的方块接到 [`mw_signal`] 的电路核心上，单机与服务端共用。
//!
//! - [`Piece`]：电路方块的种类与外观，和方块全名一一对应；[`Pieces`] 是按方块编号查的表；
//! - [`register_blocks`]：登记方块；[`activate`]：右键后换成哪一种；
//! - [`Site`]：一个维度的全部电路。宿主把方块变化告诉它，每帧或每刻推进一次，
//!   再把返回的外观改动写回世界。
//!
//! - [`Site::set_port`]：机器一类的方块把自己的某几面接进电路，见 [`PortInput`]；
//! - [`Site::held_every`]：漏斗一类按周期动作的方块，各周期边界上谁被信号停住。
//! - [`Site::sense`]：报告时间与周围情况给传感器（[`Sensor`]）；
//! - [`Site::fill`]：把框里的电路或另一片芯片的内容装进芯片；[`Site::program`] 直接装图纸。
//!
//! 强度、延时和锁存状态都在 [`Site`] 里，随它自己的存档域保存；方块名只记设置和外观。
//! 外观限量更新，所以电路翻得再快，换方块、重算光照和联网的开销也有上限。
//! 本包不认识任何宿主，也不读墙钟。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod blocks;
mod piece;
mod sensor;
mod sheet;
mod site;
mod site_capture;
mod site_chip;
mod site_hold;
mod site_look;
mod site_port;
mod site_save;
mod site_switch;
mod tone;

pub use blocks::{register_blocks, Pieces};
pub use mw_signal::{Cell, Change};
pub use piece::{activate, Gate, Look, Piece, Switch, COLORS, RECEIVERS};
pub use sensor::{Senses, Sensor, MOB_RADIUS, PLAYER_RADIUS, PULSE_STEPS};
pub use sheet::{SheetError, SHEET_CELLS, SHEET_SIDE};
pub use site::{Output, Site, BUTTON_STEPS, LOOK_BUDGET, LOOK_STEPS, STEP_MS};
pub use site_chip::{ChipSource, CHIP_RATE};
pub use site_port::{PortInput, LINK_MS};
pub use site_save::DOMAIN;
pub use tone::Tone;
