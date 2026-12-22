//! 右键状态方块的纯裁决：只按方块全名读世界，给出要改的格子，由宿主落实。
//!
//! 单机直接写世界（[`crate::toggle`]、[`crate::puzzles`] 用的是同一套规则），
//! 服务端把结果换成地形命令提交。

use crate::openable::{find, has_collision, Phase, SALOON_KEY};
use crate::puzzles::{plan_chisel, plan_rotate, CRACKED, CROSS, WIRES};
use crate::toggle::{plan_toggle, Outcome, UseCtx};
use crate::utility::{soak, BOUNCE_PAD, DESK_BELL, LIFT_PAD, SPONGE};
use mw_world::BlockPos;

/// 宿主传入的权威条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InteractCtx {
    /// 开合条件：钥匙、信号、门洞内实体数。
    pub open: UseCtx,
    /// 手持镐（创造模式视为有）。
    pub has_pickaxe: bool,
}

/// 要写入的一格：位置与目标方块全名。
pub type Write = (BlockPos, String);

/// 右键 `name` 这种方块是否由本模块裁决。
pub fn interactive(name: &str) -> bool {
    if find(name).is_some() {
        return true;
    }
    let Some(key) = name.strip_prefix("base:") else {
        return false;
    };
    let wire = |w: &&str| {
        key == *w
            || key
                .strip_prefix(*w)
                .is_some_and(|r| matches!(r, "_r1" | "_r2" | "_r3"))
    };
    key == SPONGE || key == CROSS || CRACKED.contains(&key) || WIRES.iter().any(wire)
}

/// 右键开合或凿开被拒时给玩家的原因；能做成或与本模块无关时为 `None`。
pub fn refusal(name: &str, ctx: InteractCtx) -> Option<&'static str> {
    match plan_toggle(name, ctx.open).0 {
        Outcome::NeedKey => return Some("需要信号或钥匙才能打开"),
        Outcome::Blocked => return Some("门洞里有东西，关不上"),
        _ => {}
    }
    let cracked = name
        .strip_prefix("base:")
        .is_some_and(|k| CRACKED.contains(&k));
    (cracked && !ctx.has_pickaxe).then_some("要拿着镐才能凿开")
}

/// 这种方块虽占一格，却不该挡住服务端的移动校验：开着的开合件、布帘、半高摆门、
/// 导线、门铃与贴地的实用薄板。
pub fn passable(name: &str) -> bool {
    if let Some((entry, phase)) = find(name) {
        return phase == Phase::Open || !has_collision(entry);
    }
    let Some(key) = name.strip_prefix("base:") else {
        return false;
    };
    let thin = [SALOON_KEY, LIFT_PAD, BOUNCE_PAD, DESK_BELL];
    thin.contains(&key) || (key == CROSS || WIRES.iter().any(|w| key.starts_with(w)))
}

/// 右键 `at`：给出要改的格子；缺钥匙、受阻、缺镐或不是可交互方块时返回 `None`。
pub fn interact(
    name_at: &dyn Fn(BlockPos) -> Option<String>,
    at: BlockPos,
    ctx: InteractCtx,
) -> Option<Vec<Write>> {
    let name = name_at(at)?;
    if find(&name).is_some() {
        return match plan_toggle(&name, ctx.open) {
            (Outcome::Opened | Outcome::Closed, Some(next)) => Some(vec![(at, next)]),
            _ => None,
        };
    }
    if name.strip_prefix("base:") == Some(SPONGE) {
        return soak(name_at, at);
    }
    if plan_chisel(&name, ctx.has_pickaxe) {
        return Some(vec![(at, "base:air".to_owned())]);
    }
    plan_rotate(name_at, at).map(|(writes, _)| writes)
}
