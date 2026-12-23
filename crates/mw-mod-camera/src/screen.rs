//! 监控屏站点：一格一块屏，只记着自己放哪个探头。画面由客户端按探头位置自己画。
//!
//! 站点命令：`bind x y z`（放某处的探头）、`off`（关掉）。没点过的屏是“跟随”，放相邻屏的画面，
//! 见 [`crate::wall`]。

use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 监控屏站点系统与存档域标识。
pub const SCREEN_ID: &str = "base:monitor";
/// 监控屏方块。
pub const SCREEN_BLOCK: &str = "base:monitor_screen";

/// 一块屏放什么。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Binding {
    /// 还没点过：跟着同一面墙上相邻的屏。
    #[default]
    Follow,
    /// 关掉。
    Off,
    /// 放这个位置的探头；探头没了也记着，屏上显示没有信号。
    Camera([i32; 3]),
}

/// 一块屏。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    face: u8,
    binding: Binding,
}

/// 屏的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenView {
    /// 前面朝向 0 至 3：北、东、南、西。
    pub face: u8,
    /// 放什么。
    pub binding: Binding,
}

impl Site for Screen {
    const ID: &'static str = SCREEN_ID;
    type View = ScreenView;

    fn place(args: &[&str]) -> Result<Self, String> {
        // 放下时带方块状态的朝向；屏放下后不再转。
        let face = match args {
            [] => 0,
            [f] => parse::<u8>(f)?,
            _ => return Err("监控屏放置参数应为朝向(0-3)".into()),
        };
        if face > 3 {
            return Err("监控屏朝向应为 0 至 3".into());
        }
        Ok(Self {
            face,
            binding: Binding::Follow,
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        self.binding = match (op, args) {
            ("off", []) => Binding::Off,
            ("bind", [x, y, z]) => Binding::Camera([parse(x)?, parse(y)?, parse(z)?]),
            _ => return Err("监控屏命令无效".into()),
        };
        Ok(Vec::new())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> ScreenView {
        ScreenView {
            face: self.face,
            binding: self.binding,
        }
    }

    fn encode(&self) -> Vec<u8> {
        match self.binding {
            Binding::Follow => vec![self.face, 0],
            Binding::Off => vec![self.face, 1],
            Binding::Camera(p) => [self.face, 2]
                .into_iter()
                .chain(p.iter().flat_map(|v| v.to_le_bytes()))
                .collect(),
        }
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (&face, rest) = bytes.split_first().ok_or("监控屏存档过短")?;
        let binding = match rest {
            [0] => Binding::Follow,
            [1] => Binding::Off,
            [2, rest @ ..] if rest.len() == 12 => {
                let at =
                    |i: usize| i32::from_le_bytes([rest[i], rest[i + 1], rest[i + 2], rest[i + 3]]);
                Binding::Camera([at(0), at(4), at(8)])
            }
            _ => return Err("监控屏存档内容非法".into()),
        };
        if face > 3 {
            return Err("监控屏存档朝向非法".into());
        }
        Ok(Self { face, binding })
    }
}
