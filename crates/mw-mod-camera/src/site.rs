//! 探头站点：朝向、视距、名称与通电状态，随方块独立存档。

use crate::spec::parse_spec;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const CAMERA_ID: &str = "base:camera";
/// 视距三档，单位格。
pub const RANGES: [u8; 3] = [8, 16, 32];
/// 名称最多的字数。
pub const NAME_MAX: usize = 24;

/// 视距 `range` 的探头需要的功率，单位每秒（暂定，待平衡）。
pub fn draw_of(range: u8) -> u64 {
    match range {
        8 => 5,
        16 => 10,
        _ => 20,
    }
}

/// 名称合法：非空、不超过 [`NAME_MAX`] 个字、没有控制字符。
pub(crate) fn valid_name(name: &str) -> bool {
    let n = name.chars().count();
    (1..=NAME_MAX).contains(&n) && !name.chars().any(char::is_control)
}

/// 一台探头。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Camera {
    facing: u8,
    range: u8,
    name: String,
    powered: bool,
    last_on_ms: u64,
}

/// 探头的只读视图，网页与告警读它。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraView {
    /// 朝向 0 至 5：北、东、南、西、上、下。
    pub facing: u8,
    /// 视距，格。
    pub range: u8,
    /// 名称，可能为空。
    pub name: String,
    /// 是否通电。断电时画面应为黑屏。
    pub powered: bool,
    /// 断电时是最后一次有电的游戏毫秒；通电中是这次通电的时刻。
    pub last_on_ms: u64,
}

/// 探头被拆除或破坏时的回执，宿主据此发告警。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    /// 名称，可能为空。
    pub name: String,
    /// 视距，格。
    pub range: u8,
}

impl Lost {
    /// 从拆除回执还原；不是探头回执返回 `None`。
    pub fn decode(receipt: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(receipt).ok()?.strip_prefix("lost:")?;
        let (range, name) = text.split_once(':')?;
        Some(Self {
            range: range.parse().ok()?,
            name: name.to_owned(),
        })
    }
}

impl Camera {
    /// 通电需要的功率，单位每秒（暂定，待平衡）：视距越远越费。
    pub fn draw(&self) -> u64 {
        draw_of(self.range)
    }
}

impl Site for Camera {
    const ID: &'static str = CAMERA_ID;
    type View = CameraView;

    /// 放下时可带朝向与视距：`place x y z [朝向 [视距]]`，默认朝北、16 格、没电。
    fn place(args: &[&str]) -> Result<Self, String> {
        let facing = args.first().map_or(Ok(0), |a| parse::<u8>(a))?;
        let range = args.get(1).map_or(Ok(16), |a| parse::<u8>(a))?;
        if args.len() > 2 || facing > 5 || !RANGES.contains(&range) {
            return Err("放置参数应为 朝向(0-5) 视距(8|16|32)".into());
        }
        Ok(Self {
            facing,
            range,
            name: String::new(),
            powered: false,
            last_on_ms: 0,
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("config", _) => {
                let spec = parse_spec(&args.join(" ")).ok_or("不是探头设置")??;
                // 先全部校验再落地，坏设置不留半截。
                self.facing = spec.facing.unwrap_or(self.facing);
                self.range = spec.range.unwrap_or(self.range);
                if let Some(n) = spec.name {
                    self.name = n;
                }
            }
            ("power", [on, ms]) => {
                let (on, ms) = (parse_flag(on)?, parse::<u64>(ms)?);
                // 通电带这次通电的时刻，断电带最后一次有电的时刻。
                if ms < self.last_on_ms {
                    return Err("通电时刻不能早于上次记录".into());
                }
                self.last_on_ms = ms;
                self.powered = on;
            }
            _ => return Err("探头命令无效".into()),
        }
        Ok(Vec::new())
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(format!("lost:{}:{}", self.range, self.name).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> CameraView {
        CameraView {
            facing: self.facing,
            range: self.range,
            name: self.name.clone(),
            powered: self.powered,
            last_on_ms: self.last_on_ms,
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![self.facing, self.range, u8::from(self.powered)];
        out.extend(self.last_on_ms.to_le_bytes());
        out.extend(self.name.as_bytes());
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (head, name) = bytes.split_at_checked(11).ok_or("探头存档过短")?;
        let name = std::str::from_utf8(name).map_err(|_| "探头名称不是文本")?;
        let powered = match head[2] {
            0 => false,
            1 => true,
            _ => return Err("探头通电标志错误".into()),
        };
        if head[0] > 5 || !RANGES.contains(&head[1]) || !(name.is_empty() || valid_name(name)) {
            return Err("探头存档内容非法".into());
        }
        Ok(Self {
            facing: head[0],
            range: head[1],
            name: name.to_owned(),
            powered,
            last_on_ms: u64::from_le_bytes(head[3..11].try_into().map_err(|_| "探头时钟错误")?),
        })
    }
}

fn parse_flag(s: &str) -> Result<bool, String> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("开关只能是 0 或 1".into()),
    }
}
