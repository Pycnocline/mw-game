//! 戴在饰品槽里的谐盾护符：宿主在结算直接命中前先让护盾吸收。规则在 `mw-magic`。
//!
//! 护盾余量不存档：脱战回复时间很短，读档后按满值开始。

use mw_magic::magic_misc_later::Shield;

/// 一名玩家身上的护盾。
#[derive(Clone, Debug, Default)]
pub struct ShieldCharm {
    shield: Shield,
    /// 上次结算的游戏毫秒。
    at: u64,
}

impl ShieldCharm {
    /// 在 `now` 受到 `damage` 点伤害，返回穿过护盾的点数。
    pub fn absorb(&mut self, now: u64, damage: u32) -> u32 {
        self.shield.step(now.saturating_sub(self.at), false);
        self.at = now;
        self.shield.hit(damage)
    }
}
