//! 炸药爆炸的画面：显卡上推演一小片热气流，把火、烟、尘画成和世界同向的小方块。
//!
//! 场的格数固定，炸得越大格子越粗，所以开销和炸药个数无关；没有爆炸时什么也不算。
//! 烟画进最高档的几何贴图，太阳、雾、间接光和抗锯齿都照常作用在它上面，没有半透明叠加。
//!
//! [`Stage`] 在内存里记下哪里炸了、镜头怎么震、火星飞到哪，不碰显卡；[`BlastFx`] 照它给的
//! [`Show`] 推演和画。两边只经 [`Shared`] 交接。只依赖渲染器公开的 [`mw_graphics::effect`]
//! 和 [`mw_graphics::grid`]。
#![warn(missing_docs)]

mod dice;
mod draw;
mod effect;
mod feel;
mod noise;
mod pipelines;
mod show;
mod sim;
mod stage;
mod volumes;

pub use dice::Dice;
pub use effect::BlastFx;
pub use show::{Shared, Show};
pub use stage::{Blast, Pile, Stage};

/// 附加通道的名字，也是计时面板里的那一行。
pub const ID: &str = "blast";

/// 场在三个方向各多少格。
const CELLS: [u32; 3] = [96, 80, 96];
