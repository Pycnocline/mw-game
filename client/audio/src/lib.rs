//! 音效框架：游戏事件 → 音效提示（`Cue`）→ 混音规则 → 播放指令（`Play`）→ 后端。
//!
//! 本包不依赖任何包，不碰窗口、世界和声卡。分四层，每层都能单独替换：
//! - [`Sound`]、[`Surface`]：游戏里会发出声音的事件，以及脚下或手里方块的材质类别；
//! - [`SoundTable`]：音效名到资源包里文件名的对应，资源包可以整体替换；
//! - [`Mixer`]：音量分类、距离与方位、水下和室内、冷却与发声数上限，决定一个提示要不要播、怎么播；
//! - [`Backend`]：真正出声的一层。这里只有记录用的 [`Recorder`]，声卡后端另行实现。
//!
//! 默认资源包的音效由程序化物理建模脚本生成；包里没有对应文件时用 [`synth`] 合成的占位音。
#![forbid(unsafe_code)]

mod backend;
mod cue;
mod mixer;
mod registry;
mod space;
mod stepper;
pub mod synth;
mod synth_dsp;
mod synth_surface;
mod synth_turbine;
mod synth_ui;
mod table;
mod vary;
mod wav;

pub use backend::{Backend, Category, Play, Recorder};
pub use cue::{surface_of, Cue, Sound, Surface};
pub use mixer::Mixer;
pub use registry::{attenuation, is_valid_sound_id, Channel, SoundDef, SoundRegistry};
pub use space::{Space, Surroundings};
pub use stepper::Stepper;
pub use table::SoundTable;
