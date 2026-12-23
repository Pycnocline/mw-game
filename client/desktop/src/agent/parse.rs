//! 代理世界与动作命令参数解析（纯函数，无显卡或窗口依赖）。

use serde_json::Value;

/// `blocks` 单次查询最大体积。
pub const MAX_BLOCKS_VOLUME: i64 = 4096;
/// `find` 最大搜索半径。
pub const MAX_FIND_RADIUS: i32 = 64;
/// `find` 最多返回的结果数。
pub const MAX_FIND_RESULTS: usize = 32;

/// 解析后的 `agent.look` 参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LookReq {
    /// 直接设置朝向（弧度）。
    Angles { yaw: f32, pitch: f32 },
    /// 瞄准世界坐标点（方块中心建议传入 +0.5）。
    At([f32; 3]),
}

/// 解析后的 `agent.act` 参数。
#[derive(Clone, Debug, PartialEq)]
pub struct ActReq {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
    pub attack: bool,
    pub use_item: bool,
    pub pick: bool,
    pub slot: Option<usize>,
    pub scroll: i32,
    pub seconds: f32,
}

/// 解析后的 `agent.blocks` 参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlocksReq {
    pub min: [i32; 3],
    pub max: [i32; 3],
}

/// 解析后的 `agent.find` 参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindReq {
    pub block: String,
    pub radius: i32,
}

/// 解析后的 `agent.window_click` 参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowClickReq {
    pub slot: Option<u16>,
    pub button: u8,
    pub shift: bool,
}

fn as_i32_3(v: &Value, name: &str) -> Result<[i32; 3], String> {
    let arr = v
        .as_array()
        .ok_or_else(|| format!("参数 {name} 必须是长度为 3 的整数数组"))?;
    if arr.len() != 3 {
        return Err(format!("参数 {name} 必须是长度为 3 的整数数组"));
    }
    let mut out = [0i32; 3];
    for (i, item) in arr.iter().enumerate() {
        out[i] = item
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| format!("参数 {name}[{i}] 必须是整数"))?;
    }
    Ok(out)
}

fn as_f32_3(v: &Value, name: &str) -> Result<[f32; 3], String> {
    let arr = v
        .as_array()
        .ok_or_else(|| format!("参数 {name} 必须是长度为 3 的数值数组"))?;
    if arr.len() != 3 {
        return Err(format!("参数 {name} 必须是长度为 3 的数值数组"));
    }
    let mut out = [0f32; 3];
    for (i, item) in arr.iter().enumerate() {
        out[i] = item
            .as_f64()
            .map(|n| n as f32)
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("参数 {name}[{i}] 必须是有限数值"))?;
    }
    Ok(out)
}

fn req_seconds(req: &Value, default: f32) -> Result<f32, String> {
    let s = req
        .get("seconds")
        .map(|v| {
            v.as_f64()
                .map(|n| n as f32)
                .ok_or_else(|| "参数 seconds 必须是数值".to_string())
        })
        .transpose()?
        .unwrap_or(default);
    if !s.is_finite() || !(0.0..=60.0).contains(&s) {
        return Err("参数 seconds 必须在 0 到 60 之间".into());
    }
    Ok(s)
}

/// 解析 `agent.look`。
pub fn parse_look(req: &Value) -> Result<LookReq, String> {
    if let Some(at) = req.get("at") {
        return Ok(LookReq::At(as_f32_3(at, "at")?));
    }
    let yaw = req
        .get("yaw")
        .and_then(Value::as_f64)
        .ok_or_else(|| "需要提供 at:[x,y,z] 或 yaw/pitch".to_string())? as f32;
    let pitch = req
        .get("pitch")
        .and_then(Value::as_f64)
        .ok_or_else(|| "需要提供 at:[x,y,z] 或 yaw/pitch".to_string())? as f32;
    if !yaw.is_finite() || !pitch.is_finite() {
        return Err("yaw 和 pitch 必须是有限数值".into());
    }
    Ok(LookReq::Angles { yaw, pitch })
}

/// 解析 `agent.act`。
pub fn parse_act(req: &Value) -> Result<ActReq, String> {
    let flag = |k: &str| req.get(k).and_then(Value::as_bool).unwrap_or(false);
    let slot = match req.get("slot") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| "参数 slot 必须是 0..8 的整数".to_string())?;
            if n > 8 {
                return Err("参数 slot 必须在 0..8 之间".into());
            }
            Some(n as usize)
        }
    };
    let scroll = req
        .get("scroll")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(-99, 99) as i32;
    Ok(ActReq {
        forward: flag("forward"),
        back: flag("back"),
        left: flag("left"),
        right: flag("right"),
        jump: flag("jump"),
        sneak: flag("sneak"),
        sprint: flag("sprint"),
        attack: flag("attack"),
        use_item: flag("use"),
        pick: flag("pick"),
        slot,
        scroll,
        seconds: req_seconds(req, 0.25)?,
    })
}

/// 解析 `agent.wait`。
pub fn parse_wait(req: &Value) -> Result<f32, String> {
    req_seconds(req, 0.5)
}

/// 解析 `agent.blocks`。
pub fn parse_blocks(req: &Value) -> Result<BlocksReq, String> {
    let (min, max) = if let Some(center) = req.get("center") {
        let c = as_i32_3(center, "center")?;
        let r = req
            .get("radius")
            .and_then(Value::as_i64)
            .unwrap_or(4)
            .clamp(0, 8) as i32;
        (
            [c[0] - r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] + r, c[2] + r],
        )
    } else {
        let min = as_i32_3(req.get("min").ok_or("需要提供 min/max 或 center")?, "min")?;
        let max = as_i32_3(req.get("max").ok_or("需要提供 min/max 或 center")?, "max")?;
        (min, max)
    };
    if min[0] > max[0] || min[1] > max[1] || min[2] > max[2] {
        return Err("min 不能大于 max".into());
    }
    let vol = (i64::from(max[0]) - i64::from(min[0]) + 1)
        * (i64::from(max[1]) - i64::from(min[1]) + 1)
        * (i64::from(max[2]) - i64::from(min[2]) + 1);
    if vol > MAX_BLOCKS_VOLUME {
        return Err(format!("查询体积 {vol} 超过上限 {MAX_BLOCKS_VOLUME}"));
    }
    Ok(BlocksReq { min, max })
}

/// 解析 `agent.find`。
pub fn parse_find(req: &Value) -> Result<FindReq, String> {
    let block = req
        .get("block")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("参数 block 必须是非空字符串")?
        .to_string();
    let radius = req.get("radius").and_then(Value::as_i64).unwrap_or(32);
    if !(1..=i64::from(MAX_FIND_RADIUS)).contains(&radius) {
        return Err(format!("参数 radius 必须在 1..={MAX_FIND_RADIUS} 之间"));
    }
    Ok(FindReq {
        block,
        radius: radius as i32,
    })
}

/// 解析 `agent.command`。
pub fn parse_command(req: &Value) -> Result<String, String> {
    req.get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "参数 text 必须是非空字符串".into())
}

/// 解析 `agent.interact`。
pub fn parse_interact(req: &Value) -> Result<[i32; 3], String> {
    let pos = req.get("pos").ok_or("参数 pos 缺失")?;
    as_i32_3(pos, "pos")
}

/// 解析 `agent.window_click`。
pub fn parse_window_click(req: &Value) -> Result<WindowClickReq, String> {
    let slot = req
        .get("slot")
        .and_then(Value::as_u64)
        .map(|n| u16::try_from(n).map_err(|_| "参数 slot 超出范围".to_string()))
        .transpose()?;
    let button = req.get("button").and_then(Value::as_u64).unwrap_or(0) as u8;
    let shift = req.get("shift").and_then(Value::as_bool).unwrap_or(false);
    Ok(WindowClickReq {
        slot,
        button,
        shift,
    })
}

/// 解析 `agent.events`。
pub fn parse_events(req: &Value) -> u64 {
    req.get("since").and_then(Value::as_u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_blocks_and_find_limits() {
        assert!(parse_blocks(&json!({"min":[0,0,0],"max":[15,15,15]})).is_ok());
        assert!(parse_blocks(&json!({"min":[0,0,0],"max":[20,20,20]})).is_err());
        assert!(parse_blocks(&json!({"min":[5,0,0],"max":[1,0,0]})).is_err());
        assert!(parse_blocks(&json!({"center":[0,10,0],"radius":2})).is_ok());
        assert!(parse_find(&json!({"block":"base:stone","radius":32})).is_ok());
        assert!(parse_find(&json!({"block":"base:stone","radius":65})).is_err());
        assert!(parse_find(&json!({"block":""})).is_err());
    }

    #[test]
    fn validates_look_and_act_commands() {
        assert!(parse_look(&json!({"yaw":0.0,"pitch":-0.1})).is_ok());
        assert!(parse_look(&json!({"at":[1,2,3]})).is_ok());
        assert!(parse_look(&json!({})).is_err());
        let act = parse_act(&json!({"forward":true,"pick":true,"slot":3,"seconds":0.5})).unwrap();
        assert!(act.forward && act.pick && act.slot == Some(3));
        assert!(parse_act(&json!({"slot":9})).is_err());
        assert!(parse_act(&json!({"seconds":-1})).is_err());
    }
}
