//! 把分片里的配方行转成物品表能收的配方，转不了的说明原因。

use serde_json::Value;

use super::balance::{energy_for, station_balance};
use super::{item_key, HAND_STATION};
use crate::shard_alias::canonical_key;

fn amount(list: &Value, known: &impl Fn(&str) -> bool) -> Result<Vec<(String, u64)>, &'static str> {
    let rows = list.as_array().ok_or("配方格式不符")?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let pair = row.as_array().filter(|p| p.len() == 2);
        let (Some(id), Some(n)) = (
            pair.and_then(|p| p[0].as_str()),
            pair.and_then(|p| p[1].as_u64()),
        ) else {
            return Err("配方格式不符");
        };
        if n == 0 {
            return Err("数量为 0");
        }
        let key = item_key(id);
        if !known(key) {
            return Err("引用了未登记物品");
        }
        out.push((canonical_key(key).to_owned(), n));
    }
    Ok(out)
}

/// 转换后的配方：工位、输入、单一产出、工时、能耗（徒手为 0）、是否暂定。
pub(super) type Converted = (String, Vec<(String, u64)>, (String, u64), u64, u64, bool);

/// 把分片里的一条配方转成 [`Converted`]；不能接入时返回原因。
pub(super) fn convert(
    recipe: &Value,
    known: &impl Fn(&str) -> bool,
) -> Result<Converted, &'static str> {
    let obj = recipe.as_object().ok_or("配方格式不符")?;
    if obj.keys().any(|k| {
        !matches!(
            k.as_str(),
            "inputs" | "outputs" | "machine" | "ms" | "time_ms"
        )
    }) {
        return Err("带附加规则字段");
    }
    // 机器配方的能耗与默认工时来自暂定平衡表；表里没有的工位不接入。
    let machine = match obj.get("machine") {
        None | Some(Value::Null) => None,
        Some(Value::String(m)) => Some(station_balance(item_key(m)).ok_or("工位无暂定平衡")?),
        Some(_) => return Err("配方格式不符"),
    };
    let station = machine.map_or(HAND_STATION, |b| b.station).to_owned();
    let inputs = amount(obj.get("inputs").ok_or("配方格式不符")?, known)?;
    let mut outputs = amount(obj.get("outputs").ok_or("配方格式不符")?, known)?;
    if inputs.is_empty() {
        return Err("没有输入");
    }
    if outputs.len() != 1 {
        return Err("多产出");
    }
    let given = obj.get("ms").or(obj.get("time_ms"));
    let time = match (given, machine) {
        (Some(v), _) => v.as_u64().ok_or("配方格式不符")?,
        (None, Some(b)) => b.default_ms,
        (None, None) => 0,
    };
    let energy = machine.map_or(0, |b| energy_for(b, time));
    Ok((
        station,
        inputs,
        outputs.remove(0),
        time,
        energy,
        machine.is_some(),
    ))
}
