//! 代理桌面输入与截图/帧等待命令参数解析（纯函数）。

use super::keys::{parse_key, parse_mouse_button, ParsedKey};
use serde_json::Value;
use std::path::PathBuf;
use winit::event::MouseButton;

/// 按键动作种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressAction {
    /// 按下后立即松开。
    Press,
    /// 按下并保持。
    Down,
    /// 松开。
    Up,
}

/// 鼠标动作种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    /// 移动光标。
    Move,
    /// 按下并松开。
    Click,
    /// 按下并保持。
    Down,
    /// 松开。
    Up,
}

/// 解析后的 `agent.key` 参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyReq {
    pub key: ParsedKey,
    pub action: PressAction,
}

/// 解析后的 `agent.mouse` 参数。
#[derive(Clone, Debug, PartialEq)]
pub struct MouseReq {
    pub x: f32,
    pub y: f32,
    pub button: (MouseButton, egui::PointerButton),
    pub action: MouseAction,
    pub scroll: f32,
}

/// 解析 `agent.key`。
pub fn parse_key_req(req: &Value) -> Result<KeyReq, String> {
    let key = parse_key(
        req.get("key")
            .and_then(Value::as_str)
            .ok_or("参数 key 缺失")?,
    )?;
    let action = match req
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("press")
        .to_ascii_lowercase()
        .as_str()
    {
        "press" | "tap" => PressAction::Press,
        "down" => PressAction::Down,
        "up" => PressAction::Up,
        other => return Err(format!("不支持的按键动作：{other}")),
    };
    Ok(KeyReq { key, action })
}

/// 解析 `agent.mouse`。
pub fn parse_mouse_req(req: &Value) -> Result<MouseReq, String> {
    let x = req
        .get("x")
        .and_then(Value::as_f64)
        .ok_or("参数 x 缺失或不是数值")? as f32;
    let y = req
        .get("y")
        .and_then(Value::as_f64)
        .ok_or("参数 y 缺失或不是数值")? as f32;
    if !x.is_finite() || !y.is_finite() {
        return Err("参数 x/y 必须是有限数值".into());
    }
    let button = parse_mouse_button(req.get("button").and_then(Value::as_str))?;
    let action = match req
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("click")
        .to_ascii_lowercase()
        .as_str()
    {
        "move" => MouseAction::Move,
        "click" => MouseAction::Click,
        "down" => MouseAction::Down,
        "up" => MouseAction::Up,
        other => return Err(format!("不支持的鼠标动作：{other}")),
    };
    let scroll = req.get("scroll").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    Ok(MouseReq {
        x,
        y,
        button,
        action,
        scroll,
    })
}

/// 解析 `agent.text`。
pub fn parse_text_req(req: &Value) -> Result<String, String> {
    req.get("text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "参数 text 必须是字符串".into())
}

/// 解析 `agent.screenshot`。
pub fn parse_screenshot_path(req: &Value) -> PathBuf {
    req.get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(super::default_shot_path)
}

/// 解析 `agent.frames`。
pub fn parse_frames(req: &Value) -> Result<u32, String> {
    let n = req.get("n").and_then(Value::as_u64).unwrap_or(1);
    if n == 0 || n > 600 {
        return Err("参数 n 必须在 1..=600 之间".into());
    }
    Ok(n as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_desktop_input_params() {
        assert!(parse_frames(&json!({"n":0})).is_err());
        assert_eq!(parse_frames(&json!({"n":5})).unwrap(), 5);
        assert!(parse_key_req(&json!({"key":"KeyE","action":"press"})).is_ok());
        assert!(parse_key_req(&json!({"key":"KeyE","action":"hold"})).is_err());
        assert!(parse_mouse_req(&json!({"x":100,"y":200,"button":"left"})).is_ok());
        assert!(parse_mouse_req(&json!({"x":10,"y":20,"action":"warp"})).is_err());
        assert_eq!(parse_text_req(&json!({"text":"hi"})).unwrap(), "hi");
    }
}
