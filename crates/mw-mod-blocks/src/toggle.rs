//! 右键开合：读出方块当前状态，交给 `mw_items` 的规则裁决，通过后换成另一个状态的编号。

use crate::openable::{find, open_name, Kind, Phase};
use mw_items::tools_animated_doors_later::{Curtain, Door, Dye, SlidingDoor};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

/// 宿主传入的使用条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UseCtx {
    /// 玩家是否带着钥匙（钢制门可凭钥匙手开）。
    pub has_key: bool,
    /// 该方块当前是否有信号（钢制门有信号时随信号开合）。
    pub signal: bool,
    /// 门洞内的实体数，推拉门关闭时大于 0 则受阻。
    pub inside: usize,
}

/// 一次右键的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 不是可开合方块，或所在区块未加载。
    NotOpenable,
    /// 已打开。
    Opened,
    /// 已关上。
    Closed,
    /// 钢制门需要信号或钥匙，没有开合。
    NeedKey,
    /// 门洞内有实体，没有关上。
    Blocked,
}

/// 名为 `name` 的方块右键后的结果；开合成功时附带目标方块全名。
pub(crate) fn plan_toggle(name: &str, ctx: UseCtx) -> (Outcome, Option<String>) {
    let Some((entry, phase)) = find(name) else {
        return (Outcome::NotOpenable, None);
    };
    let open = phase == Phase::Open;
    let now_open = match entry.kind {
        Kind::Door => {
            let mut d = Door {
                material: entry.material,
                open,
            };
            if !d.interact(ctx.has_key, ctx.signal) {
                return (Outcome::NeedKey, None);
            }
            d.open
        }
        Kind::Sliding => {
            let mut d = SlidingDoor { open };
            if open {
                if d.close(ctx.inside).is_err() {
                    return (Outcome::Blocked, None);
                }
            } else {
                d.open();
            }
            d.open
        }
        Kind::Curtain => {
            let mut c = Curtain::new(Dye::White);
            c.open = open;
            c.toggle();
            c.open
        }
    };
    if now_open {
        (Outcome::Opened, Some(open_name(entry.key)))
    } else {
        (Outcome::Closed, Some(format!("base:{}", entry.key)))
    }
}

/// 处理 `at` 处方块的右键开合，成功时直接写世界。
pub fn toggle(world: &mut World, reg: &dyn BlockRegistry, at: BlockPos, ctx: UseCtx) -> Outcome {
    let Some(name) = world
        .block(at)
        .and_then(|id| reg.def(id))
        .map(|d| d.name.clone())
    else {
        return Outcome::NotOpenable;
    };
    let (out, target) = plan_toggle(&name, ctx);
    let Some(target) = target else {
        return out;
    };
    let Some(next) = reg.lookup(&target) else {
        return Outcome::NotOpenable;
    };
    world.set_block_with(at, next, reg);
    out
}
