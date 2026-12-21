//! 管里在途货的画面数据：单机读本机工厂线，联机读服务端回给客户端的位置。
//!
//! 只给纯整数位置和按物品名定的颜色，画成什么样由桌面客户端决定。

use crate::game::VoxelGame;
pub use mw_factory_host::{item_color, CargoMark as PipeCargo};

impl VoxelGame {
    /// 现在管里所有在途货。联机时是最近一次服务端回来的位置；没有工厂线时为空。
    pub fn pipe_cargo(&mut self) -> Vec<PipeCargo> {
        if let Some(life) = &self.remote_life {
            let ms = life
                .cargo_at
                .map_or(0, |t| t.elapsed().as_millis().min(500) as u32);
            return life.cargo.iter().map(|m| advance(*m, ms)).collect();
        }
        self.industry()
            .map(|i| i.pipe_cargo_marks())
            .unwrap_or_default()
    }

    /// 联机：存下服务端回来的在途货位置，下一帧画出来。
    pub fn set_remote_pipe_cargo(&mut self, marks: Vec<PipeCargo>) {
        if let Some(life) = &mut self.remote_life {
            life.cargo = marks;
            life.cargo_at = Some(std::time::Instant::now());
        }
    }
}

/// 收到之后又过了 `ms` 毫秒：按速度往前走，最多走到这一格的出口，下一份回复来了再换格。
fn advance(mut m: PipeCargo, ms: u32) -> PipeCargo {
    m.permille = (m.permille + m.rate.saturating_mul(ms) / 1000).min(1000);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_keeps_moving_between_replies_but_stays_in_its_cell() {
        let m = PipeCargo {
            cell: [0; 3],
            from: None,
            to: None,
            permille: 900,
            rate: 1000,
            count: 4,
            color: 0,
        };
        assert_eq!(advance(m, 0).permille, 900);
        assert_eq!(advance(m, 50).permille, 950);
        assert_eq!(advance(m, 400).permille, 1000, "不越过格子出口");
    }
}
