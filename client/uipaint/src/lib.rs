//! 把渲染器无关的界面接到 egui：绘制命令画成 egui 图形，egui 输入事件翻译成界面事件。

mod cache;
mod compose;
mod fingers;
mod icons;
mod image;
mod input;
mod json;
mod pack_icons;
mod paint;

pub use cache::PaintCache;
pub use icons::{FlatIcons, IconSource};
pub use input::{KeyMap, Translator};
pub use pack_icons::{IconOrigin, IconPixels, PackIcons};
pub use paint::paint;
