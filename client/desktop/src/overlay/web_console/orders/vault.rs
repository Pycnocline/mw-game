//! 网页对库网下单：换算成与游戏内终端同一种 [`VaultOp`]，由游戏线程执行。

use super::Action;
use mw_console_gateway::ConsoleCommand;
use mw_net::{VaultOp, MAX_ORDER_QTY};
#[cfg(feature = "factory")]
use mw_play::VoxelGame;
use mw_world::BlockPos;
#[cfg(feature = "factory")]
use serde_json::{json, Value};

/// 指令是发给库网终端的。
pub(super) fn wants(cmd: &ConsoleCommand) -> bool {
    matches!(
        cmd,
        ConsoleCommand::PlaceOrder {
            terminal: Some(_),
            ..
        } | ConsoleCommand::CancelOrder {
            terminal: Some(_),
            ..
        } | ConsoleCommand::SetTarget {
            terminal: Some(_),
            ..
        }
    )
}

fn item_key(k: &str) -> Result<String, &'static str> {
    (!k.is_empty() && k.len() <= 64)
        .then(|| k.to_owned())
        .ok_or("bad_item")
}

pub(super) fn action(cmd: &ConsoleCommand) -> Result<Action, &'static str> {
    let (at, op) = match cmd {
        ConsoleCommand::PlaceOrder {
            recipe,
            qty,
            terminal: Some(at),
            ..
        } => (
            at,
            VaultOp::OrderStart {
                item: item_key(recipe)?,
                qty: u64::from(*qty).min(MAX_ORDER_QTY),
            },
        ),
        ConsoleCommand::CancelOrder {
            order,
            terminal: Some(at),
        } => (at, VaultOp::OrderCancel { id: *order }),
        ConsoleCommand::SetTarget {
            item,
            keep_at_least,
            keep_at_most: None,
            node: None,
            terminal: Some(at),
        } => {
            if !(1..=MAX_ORDER_QTY).contains(keep_at_least) {
                return Err("bad_target");
            }
            (
                at,
                VaultOp::Keep {
                    item: item_key(item)?,
                    target: *keep_at_least,
                },
            )
        }
        _ => return Err("not_supported"),
    };
    let [x, y, z] = *at;
    Ok(Action::Vault {
        term: BlockPos::new(x, y, z),
        op,
    })
}

#[cfg(feature = "factory")]
pub(super) fn execute(game: &mut VoxelGame, term: BlockPos, op: &VaultOp) -> Result<Value, String> {
    #[cfg(feature = "vault")]
    if game.order_apply(term, op) {
        return Ok(json!({"terminal": [term.x, term.y, term.z]}));
    }
    #[cfg(not(feature = "vault"))]
    let _ = (game, term, op);
    Err("refused".to_owned())
}
