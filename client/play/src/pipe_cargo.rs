//! 管里在途货的画面数据：单机读本机工厂线，联机读服务端回给客户端的位置。
//!
//! 只给纯整数位置和按物品名定的颜色，画成什么样由桌面客户端决定。

use crate::game::VoxelGame;
pub use mw_factory_host::{item_color, CargoMark as PipeCargo};

impl VoxelGame {
    /// 现在管里所有在途货。联机时是最近一次服务端回来的位置；没有工厂线时为空。
    pub fn pipe_cargo(&mut self) -> Vec<PipeCargo> {
        if let Some(life) = &self.remote_life {
            return life.cargo.clone();
        }
        self.industry()
            .map(|i| i.pipe_cargo_marks())
            .unwrap_or_default()
    }

    /// 联机：存下服务端回来的在途货位置，下一帧画出来。
    pub fn set_remote_pipe_cargo(&mut self, marks: Vec<PipeCargo>) {
        if let Some(life) = &mut self.remote_life {
            life.cargo = marks;
        }
    }
}
