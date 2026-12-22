//! 研究台方块的占位站点：研究进度是团队共享的世界级系统（见 `research.rs`），
//! 这里只记“这一格有一张研究台”，让站点页能按坐标认出它。拆掉不丢研究进度。

use mw_runtime::sites::Site;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const DESK_ID: &str = "base:research_desk_site";

/// 一张研究台。没有自己的状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResearchDesk;

impl Site for ResearchDesk {
    const ID: &'static str = DESK_ID;
    type View = ResearchDesk;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self)
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Err("研究台没有自己的操作".into())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }
    fn view(&self) -> Self {
        Self
    }
    fn encode(&self) -> Vec<u8> {
        Vec::new()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() {
            Ok(Self)
        } else {
            Err("研究台存档应为空".into())
        }
    }
}
