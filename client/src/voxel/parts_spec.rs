//! Template expansion for multi-box block models. Reads the pack's
//! `models/templates.json` and a block's `parts` object and produces plain
//! boxes: integer corners in world units (1/32 block) and one texture name per
//! face. No world types, no files, no GPU, so it can be replaced on its own.
use serde_json::{Map, Value};

/// World box units per pack unit. Pack coordinates are in 1/16 block and must
/// be multiples of 0.5, which the world stores as whole 1/32 steps.
pub const WORLD_PER_PACK: f64 = 2.0;
/// Face order used everywhere: +x, -x, +y, -y, +z, -z.
pub const FACE_KEYS: [&str; 6] = ["east", "west", "up", "down", "south", "north"];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoxSpec {
    pub from: [u8; 3],
    pub to: [u8; 3],
    /// Texture name for each face; every face of a box must have one.
    pub faces: [String; 6],
}

/// The three groups a model can have after expansion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PartSpec {
    /// Always drawn (connectors).
    pub core: Vec<BoxSpec>,
    /// One arm authored along +X (connectors).
    pub arm: Vec<BoxSpec>,
    /// Static body (machines).
    pub boxes: Vec<BoxSpec>,
}

fn number(v: &Value, params: &Map<String, Value>, what: &str) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("{what}: 不是数字")),
        Value::Object(o) => {
            let name = o
                .get("param")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{what}: 缺少 param"))?;
            let base = params
                .get(name)
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("{what}: 参数 {name} 缺失或不是数字"))?;
            let add = o.get("add").map_or(Ok(0.), |a| {
                a.as_f64().ok_or_else(|| format!("{what}: add 不是数字"))
            })?;
            Ok(base + add)
        }
        _ => Err(format!("{what}: 只支持数字、参数引用和参数加数字")),
    }
}

fn texture(v: &Value, params: &Map<String, Value>) -> Result<String, String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Object(o) => {
            let name = o.get("param").and_then(Value::as_str).ok_or("缺少 param")?;
            match params.get(name) {
                Some(Value::String(s)) => Ok(s.clone()),
                _ => Err(format!("参数 {name} 缺失或不是贴图名")),
            }
        }
        _ => Err("贴图名应为字符串或参数引用".into()),
    }
}

fn corner(v: Option<&Value>, params: &Map<String, Value>, what: &str) -> Result<[u8; 3], String> {
    let list = v.and_then(Value::as_array).filter(|l| l.len() == 3);
    let list = list.ok_or_else(|| format!("{what} 应为三个数"))?;
    let mut out = [0u8; 3];
    for (k, item) in list.iter().enumerate() {
        let x = number(item, params, what)? * WORLD_PER_PACK;
        if x.fract() != 0. || !(0. ..=255.).contains(&x) {
            return Err(format!(
                "{what} 的坐标必须是 0.5 的整数倍：{}",
                x / WORLD_PER_PACK
            ));
        }
        out[k] = x as u8;
    }
    Ok(out)
}

/// Face table with priority: a named face, then `front` (north), then `side`
/// (the four vertical faces), then `all`.
fn faces(v: Option<&Value>, params: &Map<String, Value>) -> Result<[String; 6], String> {
    let table = v.and_then(Value::as_object).ok_or("盒子缺少 faces")?;
    let side = |i: usize| matches!(i, 0 | 1 | 4 | 5);
    let mut out: [String; 6] = Default::default();
    for (i, slot) in out.iter_mut().enumerate() {
        let pick = [
            Some(FACE_KEYS[i]),
            (i == 5).then_some("front"),
            side(i).then_some("side"),
            Some("all"),
        ];
        let key = pick.into_iter().flatten().find(|k| table.contains_key(*k));
        let key = key.ok_or_else(|| format!("{} 面没有贴图", FACE_KEYS[i]))?;
        *slot = texture(&table[key], params)?;
    }
    Ok(out)
}

fn boxes(list: Option<&Value>, params: &Map<String, Value>) -> Result<Vec<BoxSpec>, String> {
    let Some(list) = list else {
        return Ok(Vec::new());
    };
    let list = list.as_array().ok_or("盒子表应为数组")?;
    list.iter()
        .enumerate()
        .map(|(n, b)| {
            let at = |e: String| format!("第 {} 个盒子：{e}", n + 1);
            let (from, to) = (
                corner(b.get("from"), params, "from").map_err(at)?,
                corner(b.get("to"), params, "to").map_err(at)?,
            );
            if (0..3).any(|k| from[k] >= to[k]) {
                return Err(at("from 各分量必须小于 to".into()));
            }
            Ok(BoxSpec {
                from,
                to,
                faces: faces(b.get("faces"), params).map_err(at)?,
            })
        })
        .collect()
}

/// A pack's template table.
#[derive(Clone, Debug, Default)]
pub struct Templates(Map<String, Value>);

impl Templates {
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| format!("templates.json：{e}"))?;
        let table = root.get("templates").and_then(Value::as_object);
        Ok(Self(table.ok_or("templates.json 缺少 templates")?.clone()))
    }

    /// Expands a block's `parts` value: either `{"template", "params"}` or the
    /// groups written out as literal boxes.
    pub fn expand(&self, parts: &Value) -> Result<PartSpec, String> {
        let empty = Map::new();
        let (source, params) = match parts.get("template").and_then(Value::as_str) {
            Some(name) => {
                let t = self.0.get(name).ok_or_else(|| format!("没有模板 {name}"))?;
                let given = parts
                    .get("params")
                    .and_then(Value::as_object)
                    .unwrap_or(&empty);
                let declared = t.get("params").and_then(Value::as_array);
                let reserved = t.get("reserved").and_then(Value::as_array);
                let listed =
                    |l: Option<&Vec<Value>>, p: &str| l.is_some_and(|l| l.iter().any(|v| v == p));
                if let Some(missing) = declared
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .find(|p| !given.contains_key(*p) && !listed(reserved, p))
                {
                    return Err(format!("模板 {name} 缺少参数 {missing}"));
                }
                (t, given)
            }
            None => (parts, &empty),
        };
        Ok(PartSpec {
            core: boxes(source.get("core"), params)?,
            arm: boxes(source.get("arm"), params)?,
            boxes: boxes(source.get("boxes"), params)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn templates() -> Templates {
        Templates::parse(
            &json!({"format": 1, "templates": {
                "post": {"params": ["lo", "hi", "tex"], "core": [
                    {"from": [{"param": "lo"}, 0, {"param": "lo", "add": 0.5}],
                     "to": [{"param": "hi"}, 16, {"param": "hi"}],
                     "faces": {"all": {"param": "tex"}, "up": "cap"}}]},
                "plate": {"params": ["icon"], "reserved": ["icon"], "boxes": [
                    {"from": [0, 0, 0], "to": [1, 1, 1], "faces": {"all": "edge"}}]}
            }})
            .to_string(),
        )
        .unwrap()
    }

    fn block(params: Value) -> Value {
        json!({"template": "post", "params": params})
    }

    #[test]
    fn parameters_and_half_units_become_world_units() {
        let p = templates()
            .expand(&block(json!({"lo": 5, "hi": 11, "tex": "metal"})))
            .unwrap();
        let b = &p.core[0];
        assert_eq!((b.from, b.to), ([10, 0, 11], [22, 32, 22]));
        assert_eq!(b.faces[2], "cap");
        assert_eq!(b.faces[0], "metal");
    }

    #[test]
    fn same_inputs_give_the_same_boxes() {
        let t = templates();
        let params = json!({"lo": 5, "hi": 11, "tex": "m"});
        assert_eq!(t.expand(&block(params.clone())), t.expand(&block(params)));
    }

    #[test]
    fn quarter_units_and_unknown_templates_and_missing_params_are_errors() {
        let t = templates();
        assert!(t
            .expand(&block(json!({"lo": 5.25, "hi": 11, "tex": "m"})))
            .unwrap_err()
            .contains("0.5"));
        assert!(t
            .expand(&json!({"template": "nope"}))
            .unwrap_err()
            .contains("nope"));
        assert!(t
            .expand(&block(json!({"lo": 5, "hi": 11})))
            .unwrap_err()
            .contains("tex"));
        assert!(t
            .expand(&block(json!({"lo": 11, "hi": 5, "tex": "m"})))
            .unwrap_err()
            .contains("小于"));
    }

    #[test]
    fn reserved_parameters_may_stay_unset() {
        assert_eq!(
            templates()
                .expand(&json!({"template": "plate", "params": {}}))
                .unwrap()
                .boxes
                .len(),
            1
        );
    }

    #[test]
    fn face_keys_resolve_by_priority() {
        let p = templates()
            .expand(
                &json!({"boxes": [{"from": [0, 0, 0], "to": [1, 1, 1], "faces": {
                "all": "a", "side": "s", "front": "f", "up": "u", "east": "e"}}]}),
            )
            .unwrap();
        // +x east, -x side, +y up, -y all, +z side, -z front.
        assert_eq!(
            p.boxes[0].faces,
            ["e", "s", "u", "a", "s", "f"].map(String::from)
        );
    }
}
