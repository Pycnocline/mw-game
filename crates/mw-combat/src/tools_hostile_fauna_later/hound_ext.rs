//! 工作犬的方位提示、吠叫、倒下与跟随。

use super::effects::step;
use super::HOUND_MIN_STAGE;
use crate::Hound;
use mw_coord::Coord;

/// 八方位，北为 z 减小方向，东为 x 增大方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compass {
    /// 北。
    N,
    /// 东北。
    NE,
    /// 东。
    E,
    /// 东南。
    SE,
    /// 南。
    S,
    /// 西南。
    SW,
    /// 西。
    W,
    /// 西北。
    NW,
}

/// 从 `from` 看向 `to` 的八方位，同点返回 `None`。
pub fn compass(from: [Coord; 3], to: [Coord; 3]) -> Option<Compass> {
    let (dx, dz) = (
        i64::from(to[0]) - i64::from(from[0]),
        i64::from(to[2]) - i64::from(from[2]),
    );
    let (ax, az) = (dx.abs(), dz.abs());
    if ax == 0 && az == 0 {
        return None;
    }
    let (east, south) = (dx > 0, dz > 0);
    Some(if az * 2 <= ax {
        if east {
            Compass::E
        } else {
            Compass::W
        }
    } else if ax * 2 <= az {
        if south {
            Compass::S
        } else {
            Compass::N
        }
    } else {
        match (east, south) {
            (true, true) => Compass::SE,
            (true, false) => Compass::NE,
            (false, true) => Compass::SW,
            (false, false) => Compass::NW,
        }
    })
}

/// 工作犬的一次吠叫：最近的敌对生物位置与界面提示方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bark {
    /// 最近敌对生物的位置。
    pub target: [Coord; 3],
    /// 界面提示的方向。
    pub direction: Compass,
}

/// 工作犬是否会攻击：不会，只吠叫。
pub const fn hound_attacks() -> bool {
    false
}

/// 工作犬是否已在该阶段出现。
pub fn hound_appears(stage: u8) -> bool {
    stage >= HOUND_MIN_STAGE
}

/// 已驯服且未倒下的工作犬在 8 格内发现敌对生物时吠叫；目标取最近者。
pub fn hound_bark(
    hound: &Hound,
    me: [Coord; 3],
    hostiles: &[[Coord; 3]],
    now_ms: u64,
) -> Option<Bark> {
    let target = hound.alert_at(me, hostiles, now_ms)?;
    Some(Bark {
        target,
        direction: compass(me, target)?,
    })
}

/// 工作犬受到伤害：不会死亡，只倒下 60 秒；返回恢复时刻（毫秒）。
pub fn hound_hurt(hound: &mut Hound, now_ms: u64) -> u64 {
    hound.knock_down(now_ms);
    hound.down_until
}

/// 已驯服的工作犬跟随玩家时本刻的一步（各轴 -1、0、1）；未驯服或倒下不动。
pub fn hound_follow_step(
    hound: &Hound,
    me: [Coord; 3],
    owner: [Coord; 3],
    now_ms: u64,
) -> [i32; 3] {
    if !hound.tamed() || hound.is_down(now_ms) {
        return [0; 3];
    }
    [step(me[0], owner[0]), 0, step(me[2], owner[2])]
}
