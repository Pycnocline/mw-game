//! 改动与概况的 JSON 形状。改动沿用网页指令的字段名，页面可以把同一份意图拿来预演。

use mw_rehearsal::{Change, Report};
use serde_json::{json, Value};

fn pos(v: &Value) -> Result<[i32; 3], String> {
    let n = |i: usize| {
        v.get(i)
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| "缺少坐标".to_owned())
    };
    Ok([n(0)?, n(1)?, n(2)?])
}

fn key(v: &Value) -> Result<String, String> {
    v.as_str()
        .filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .map(str::to_owned)
        .ok_or_else(|| "物品键不合法".to_owned())
}

fn count(v: &Value) -> Result<u32, String> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| "数量不合法".to_owned())
}

pub(crate) fn change(bytes: &[u8]) -> Result<Change, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|_| "改动不是 JSON")?;
    Ok(match v["type"].as_str() {
        Some("PlaceOrder") => Change::Order {
            desk: pos(&v["desk"])?,
            item: key(&v["recipe"])?,
            qty: count(&v["qty"])?,
        },
        Some("SetRecipe") => Change::Recipe {
            at: pos(&v["at"])?,
            recipe: match &v["recipe"] {
                Value::Null => None,
                n => Some(count(n)?),
            },
        },
        Some("SetTarget") => Change::Target {
            node: pos(&v["node"])?,
            item: key(&v["item"])?,
            keep: count(&v["keep_at_least"])?,
        },
        _ => return Err("预演不支持这种改动".into()),
    })
}

pub(crate) fn report(r: &Report) -> String {
    let machines: Vec<Value> = r
        .machines
        .iter()
        .map(|m| {
            json!({
                "pos": m.pos,
                "block": m.block,
                "state": format!("{:?}", m.state).to_lowercase(),
                "reason": m.reason,
                "reason_item": m.reason_item,
                "recipes": m.recipes,
            })
        })
        .collect();
    let routes: Vec<Value> = r
        .routes
        .iter()
        .map(|(pos, lines)| json!({"pos": pos, "lines": lines}))
        .collect();
    json!({
        "elapsed_ms": r.elapsed_ms,
        "machines": machines,
        "totals": r.totals,
        "names": r.names,
        "routes": routes,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_use_the_command_field_names() {
        let c = change(br#"{"type":"PlaceOrder","recipe":"gear","qty":4,"desk":[1,2,3]}"#);
        assert_eq!(
            c,
            Ok(Change::Order {
                desk: [1, 2, 3],
                item: "gear".into(),
                qty: 4
            })
        );
        assert!(change(br#"{"type":"PlaceOrder","recipe":"a:b","qty":4,"desk":[1,2,3]}"#).is_err());
        assert!(change(br#"{"type":"DeleteWorld"}"#).is_err());
    }
}
