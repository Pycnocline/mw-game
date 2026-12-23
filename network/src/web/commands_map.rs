//! 网页指令到权威线程动作的换算，不碰状态。

use super::commands::Action;
use mw_console_gateway::ConsoleCommand;
use mw_mod_factory::{FactoryOp, Kind};
use mw_vault_host::{VaultOp, MAX_ORDER_QTY};

/// 物品键只含字母、数字、下划线，防止拼进设置行时夹带分隔符。
fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 48 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// 库网操作按物品键查表，不拼进设置行，只限长度。
fn item_key(k: &str) -> Result<String, &'static str> {
    (!k.is_empty() && k.len() <= 64)
        .then(|| k.to_owned())
        .ok_or("bad_item")
}

fn op(kind: Kind, pos: [i32; 3], item: String) -> Action {
    Action::Op(FactoryOp {
        kind,
        pos,
        item,
        n: 1,
    })
}

/// 把网页指令转成权威线程的动作；不支持或参数不对时给出原因。
pub(super) fn action_of(cmd: &ConsoleCommand) -> Result<Action, &'static str> {
    match cmd {
        ConsoleCommand::PlaceOrder {
            recipe,
            qty,
            terminal: Some(pos),
            ..
        } => Ok(Action::Vault {
            pos: *pos,
            op: VaultOp::OrderStart {
                item: item_key(recipe)?,
                qty: u64::from(*qty).min(MAX_ORDER_QTY),
            },
        }),
        ConsoleCommand::CancelOrder {
            order,
            terminal: Some(pos),
        } => Ok(Action::Vault {
            pos: *pos,
            op: VaultOp::OrderCancel { id: *order },
        }),
        ConsoleCommand::SetTarget {
            item,
            keep_at_least,
            keep_at_most: None,
            node: None,
            terminal: Some(pos),
        } => Ok(Action::Vault {
            pos: *pos,
            op: VaultOp::Keep {
                item: item_key(item)?,
                target: (1..=MAX_ORDER_QTY)
                    .contains(keep_at_least)
                    .then_some(*keep_at_least)
                    .ok_or("bad_target")?,
            },
        }),
        ConsoleCommand::PlaceOrder {
            recipe,
            qty,
            desk: Some(desk),
            ..
        } => {
            if !valid_key(recipe) {
                return Err("bad_item");
            }
            Ok(op(
                Kind::Configure,
                *desk,
                format!("route:order:{recipe}:{qty}"),
            ))
        }
        ConsoleCommand::PlaceOrder { desk: None, .. } => Err("desk_required"),
        ConsoleCommand::SetRecipe { at, recipe } => {
            Ok(op(Kind::Choose, *at, mw_mod_factory::recipe_item(*recipe)))
        }
        ConsoleCommand::SetTarget {
            item,
            keep_at_least,
            keep_at_most,
            node,
            terminal: None,
        } => {
            let Some(node) = *node else {
                return Err("node_required");
            };
            if keep_at_most.is_some() {
                return Err("keep_at_most_unsupported");
            }
            if !valid_key(item) {
                return Err("bad_item");
            }
            let keep = u32::try_from(*keep_at_least).map_err(|_| "bad_target")?;
            Ok(Action::Target {
                node,
                item: item.clone(),
                keep,
            })
        }
        _ => Err("not_supported"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::commands::{WebOps, WebSink};
    use mw_console_gateway::{CommandSink, Envelope, Role, Scope};
    use std::sync::Arc;

    fn parse(cmd: &str) -> ConsoleCommand {
        let text = format!(
            r#"{{"account":7,"device":1,"op":1,"scope":{{"team":7,"base":1}},"cmd":{cmd}}}"#
        );
        Envelope::from_json(&text).unwrap().cmd
    }

    #[test]
    fn commands_become_the_same_setting_lines_as_in_game() {
        let order = parse(
            r#"{"type":"PlaceOrder","recipe":"copper_dust","qty":4,"deadline_ms":null,"desk":[2,1,3]}"#,
        );
        let Ok(Action::Op(o)) = action_of(&order) else {
            panic!("order")
        };
        assert_eq!(
            (o.kind, o.pos, o.item.as_str()),
            (Kind::Configure, [2, 1, 3], "route:order:copper_dust:4")
        );
        let pick = parse(r#"{"type":"SetRecipe","at":[1,2,3],"recipe":5}"#);
        let Ok(Action::Op(o)) = action_of(&pick) else {
            panic!("recipe")
        };
        assert_eq!((o.kind, o.item.as_str()), (Kind::Choose, "recipe:5"));
        let auto = parse(r#"{"type":"SetRecipe","at":[1,2,3],"recipe":null}"#);
        let Ok(Action::Op(o)) = action_of(&auto) else {
            panic!("auto")
        };
        assert_eq!(o.item, "recipe:auto");
    }

    #[test]
    fn bad_keys_and_missing_coordinates_are_refused_before_queueing() {
        let inject = parse(
            r#"{"type":"PlaceOrder","recipe":"a:b","qty":4,"deadline_ms":null,"desk":[2,1,3]}"#,
        );
        assert_eq!(action_of(&inject).err(), Some("bad_item"));
        let nowhere = parse(r#"{"type":"PlaceOrder","recipe":"a","qty":4,"deadline_ms":null}"#);
        assert_eq!(action_of(&nowhere).err(), Some("desk_required"));
        let max = parse(
            r#"{"type":"SetTarget","item":"a","keep_at_least":1,"keep_at_most":3,"node":[1,1,1]}"#,
        );
        assert_eq!(action_of(&max).err(), Some("keep_at_most_unsupported"));
        assert_eq!(
            action_of(&parse(r#"{"type":"PostMessage","text":"x"}"#)).err(),
            Some("not_supported")
        );
    }

    #[test]
    fn only_the_players_own_team_is_in_scope() {
        let sink = WebSink {
            ops: Arc::new(WebOps::default()),
        };
        assert_eq!(sink.role(7, Scope { team: 7, base: 1 }), Some(Role::Manage));
        assert_eq!(sink.role(7, Scope { team: 8, base: 1 }), None);
    }
}
