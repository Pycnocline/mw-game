//! 实验版的修正网络：通用超分（FSR 3）先放大一遍，再由自己训练的小 U 形网络决定每个像素
//! 信历史、信本帧样本还是信通用结果。整个推理是计算着色器，不带推理库。
//!
//! 实现 [`mw_graphics::Upscaler`]，由宿主经 [`mw_graphics::Renderer::set_upscaler`] 装上。要求颜色是
//! 线性亮度、渲染比例 50%。任何一步不成都返回原因，引擎退回原来的超分。
//!
//! 通道数从权重文件里读，同一结构换宽度、换权重不用改代码；格式见 [`Weights`]。
#![warn(missing_docs)]

mod buffers;
mod build;
mod layout;
mod record;
mod shaders;
mod weights;

pub use record::Correct;
pub use weights::Weights;

/// 本包认得的网络结构名。
pub const ARCH: &str = "mw-correct-unet-v1";

/// 随游戏编进去的权重。
pub const BUILTIN: &[u8] = include_bytes!("../weights/correct-unet-v1.mwnn");
