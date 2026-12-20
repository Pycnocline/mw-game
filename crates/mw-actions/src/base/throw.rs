//! 丢出：玩家（手持格或光标上的堆减少）→ 掉落（在眼前生成一堆）。
//!
//! 丢出的方向由请求里的两个角度给出，速度大小与出手位置由本层定，所以客户端改不了
//! 丢多快、丢多远。创造模式丢出手持格的一份不扣料，多出来的一份记为 `Spawn`。

use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::Part;
use mw_mod_drops::{DropsDomain, Intent as DropsIntent};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Place, Reason, Reject, ResKey};

/// 丢出手持格。
pub const FROM_HELD: u8 = 0;
/// 丢出光标上的堆（拖到窗口外）。
pub const FROM_CURSOR: u8 = 1;

/// 丢出后拾取冷却，毫秒。
const DELAY_MS: u32 = 1600;

/// 把水平角与俯仰角（弧度）编成请求里的两个 16 位数：水平角占整圈，俯仰角占 -90 到 90 度。
pub fn encode_aim(yaw: f32, pitch: f32) -> [u16; 2] {
    let turns = (yaw / std::f32::consts::TAU).rem_euclid(1.0);
    let up = (pitch / std::f32::consts::PI + 0.5).clamp(0.0, 1.0);
    [
        (turns * 65536.0) as u32 as u16,
        (up * 65535.0).round() as u16,
    ]
}

/// 请求里的角度还原成朝向单位向量，与玩家视线方向的写法一致。
fn direction(aim: [u16; 2]) -> [f32; 3] {
    let yaw = f32::from(aim[0]) / 65536.0 * std::f32::consts::TAU;
    let pitch = (f32::from(aim[1]) / 65535.0 - 0.5) * std::f32::consts::PI;
    let (s, c) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    [s * cp, sp, -c * cp]
}

/// 玩家一侧的操作清单。
type Steps = Vec<(Op, Book)>;

/// 要丢的物品键、件数，以及玩家一侧的操作。
fn plan(
    views: &BaseViews<'_>,
    player: u64,
    from: u8,
    count: u32,
) -> Result<(ResKey, u32, Steps), Reject> {
    if count == 0 {
        return Err(Reject::Invalid("丢出件数须为正"));
    }
    let reg = views.player.registry();
    let active = views.player.core(player).ok_or(Reject::Missing)?.active();
    match from {
        FROM_HELD => {
            let stack = active.held().ok_or(Reject::Missing)?;
            if count > stack.count {
                return Err(Reject::Invalid("丢出件数超过手持数量"));
            }
            let key = res_key(reg, stack);
            if views.creative(player) {
                return Ok((key, count, Vec::new()));
            }
            let take = Op::TakeSlot {
                slot: u16::try_from(active.selected).map_err(|_| Reject::Invalid("选中格无效"))?,
                key: key.clone(),
                count,
            };
            Ok((key, count, vec![(take, Book::Transfer)]))
        }
        FROM_CURSOR => {
            let cursor = active.cursor.0.ok_or(Reject::Missing)?;
            if count > cursor.count {
                return Err(Reject::Invalid("丢出件数超过光标数量"));
            }
            let key = res_key(reg, cursor);
            let left = (cursor.count > count).then(|| (key.clone(), cursor.count - count));
            let set = Op::SetCursor {
                from: Some((key.clone(), cursor.count)),
                to: left,
            };
            Ok((key, count, vec![(set, Book::Transfer)]))
        }
        _ => Err(Reject::Invalid("未知丢出来源")),
    }
}

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    from: u8,
    count: u32,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (_, _, ops) = plan(views, player, from, count)?;
    player_part(views, player, ops, plans)
}

pub(crate) fn check_drops(
    views: &BaseViews<'_>,
    player: u64,
    (from, count, aim): (u8, u32, [u16; 2]),
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (key, count, ops) = plan(views, player, from, count)?;
    let eye = views.eye(player).ok_or(Reject::Missing)?;
    let dir = direction(aim);
    let mut pos: [f32; 3] = std::array::from_fn(|i| eye[i] + dir[i] * 0.4);
    pos[1] -= 0.2;
    let mut vel = dir.map(|v| v * 5.0);
    vel[1] += 1.5;
    let intent = DropsIntent::Spawn {
        pos,
        vel,
        key,
        count,
        delay_ms: DELAY_MS,
    };
    let checked = DropsDomain::check(views.drops, &intent)?;
    plans.drops = Some(checked.plan.clone());
    let mut part = Part::of::<DropsDomain>(&checked);
    if !ops.is_empty() {
        // 搬运：玩家一侧减少的行与地面增加的行直接对冲，不留凭空来源。
        part.ledger
            .0
            .retain(|(_, place, _)| !matches!(place, Place::Mint(Reason::Spawn)));
    }
    Ok(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encoded_angles_come_back_as_the_same_direction() {
        // 期望值按视线公式手算：yaw 0 朝 -z，yaw 90° 朝 +x，抬头 45° 的 y 分量是 sin 45°。
        for (yaw, pitch, want) in [
            (0.0f32, 0.0f32, [0.0, 0.0, -1.0]),
            (std::f32::consts::FRAC_PI_2, 0.0, [1.0, 0.0, 0.0]),
            (
                0.0,
                std::f32::consts::FRAC_PI_4,
                [
                    0.0,
                    std::f32::consts::FRAC_1_SQRT_2,
                    -std::f32::consts::FRAC_1_SQRT_2,
                ],
            ),
            (-1.0, -0.5, [-0.7385, -0.4794, -0.4741]),
        ] {
            let got = direction(encode_aim(yaw, pitch));
            for i in 0..3 {
                assert!((got[i] - want[i]).abs() < 2e-3, "{yaw} {pitch} {got:?}");
            }
        }
    }
}
