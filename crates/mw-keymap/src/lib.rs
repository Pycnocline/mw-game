//! 按键动作登记表与冲突规则。底座和玩法扩展都只“登记动作”，物理键归玩家管。
//!
//! - 一个动作写明 id、名称、适用场景和建议按键，见 [`ActionDef`]。
//! - 场景分层（[`Scene`]）：不同层绑同一个键不算冲突。
//! - 扩展的建议键撞上已占的键时默认不绑，绝不覆盖；玩家自己改出的冲突照实保留并可查。
//!
//! 组合键写成 `Ctrl+Alt+Shift+KeyG` 这样的字符串（修饰键顺序固定），键名是物理键名。
//! 本包不依赖窗口、图形或任何项目包；持久化只需保存 [`Keymap::overrides`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod chord;
mod extensions;
mod keymap;
mod scene;

pub use chord::{chord, split_chord};
pub use extensions::{Extensions, Target, Trigger};
pub use keymap::{ActionDef, Keymap, RegisterError};
pub use scene::Scene;
