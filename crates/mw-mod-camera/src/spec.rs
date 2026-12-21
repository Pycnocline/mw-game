//! 探头的设置文本：`camera:facing=2,range=16,name=东门`。
//!
//! 与分拣管、调度节点的设置同一条路（统一的设置命令），文本里没有坐标，位置由命令自带。

use crate::site::{valid_name, RANGES};

/// 设置文本的前缀。
pub const SPEC_PREFIX: &str = "camera:";

/// 解析后的设置：没写的字段保持原样。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// 朝向 0 至 5：北、东、南、西、上、下。
    pub facing: Option<u8>,
    /// 视距，格。
    pub range: Option<u8>,
    /// 名称。
    pub name: Option<String>,
}

/// 解析设置文本。不是探头设置返回 `None`；是探头设置但内容非法返回 `Some(Err)`。
pub fn parse_spec(text: &str) -> Option<Result<Spec, String>> {
    let mut rest = text.strip_prefix(SPEC_PREFIX)?;
    let mut spec = Spec::default();
    while !rest.is_empty() {
        if let Some(name) = rest.strip_prefix("name=") {
            if !valid_name(name) {
                return Some(Err("探头名称为空、过长或含控制字符".into()));
            }
            spec.name = Some(name.to_owned());
            break;
        }
        let (pair, tail) = rest.split_once(',').unwrap_or((rest, ""));
        rest = tail;
        let Some((k, v)) = pair.split_once('=') else {
            return Some(Err(format!("设置项 {pair} 缺少等号")));
        };
        match k {
            "facing" => match v.parse::<u8>() {
                Ok(f) if f < 6 => spec.facing = Some(f),
                _ => return Some(Err("朝向只能是 0 至 5".into())),
            },
            "range" => match v.parse::<u8>() {
                Ok(r) if RANGES.contains(&r) => spec.range = Some(r),
                _ => return Some(Err("视距只能是 8、16 或 32".into())),
            },
            _ => return Some(Err(format!("不认识的设置项 {k}"))),
        }
    }
    Some(Ok(spec))
}

/// [`parse_spec`] 的逆。空设置得到 `camera:`。
pub fn encode_spec(spec: &Spec) -> String {
    let mut parts = Vec::new();
    if let Some(f) = spec.facing {
        parts.push(format!("facing={f}"));
    }
    if let Some(r) = spec.range {
        parts.push(format!("range={r}"));
    }
    if let Some(n) = &spec.name {
        parts.push(format!("name={n}"));
    }
    format!("{SPEC_PREFIX}{}", parts.join(","))
}
