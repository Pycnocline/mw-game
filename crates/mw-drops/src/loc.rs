//! 掉落物所属维度、附着空间与参考系标识。
//!
//! 相同局部坐标处于不同空间时严格隔离：不跨空间合并、不跨空间吸附、不跨空间拾取。

/// 普通世界默认维度标识。
pub const DEFAULT_DIM: &str = "base:overworld";

/// 普通世界静止参考系默认标识。
pub const DEFAULT_FRAME: &str = "base:world";

/// 掉落物所属的维度、可选附着空间与参考系标识。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DropLocation {
    /// 所属维度标识（例如 `"base:overworld"`）。
    pub dim: String,
    /// 所属附着空间编号；`None` 表示普通世界外层空间。
    pub space: Option<u32>,
    /// 所属参考系标识（例如 `"base:world"` 或 `"space:1"`）。
    pub frame: String,
}

impl Default for DropLocation {
    fn default() -> Self {
        Self::overworld()
    }
}

impl DropLocation {
    /// 构造普通世界静止参考系位置。
    #[must_use]
    pub fn overworld() -> Self {
        Self {
            dim: DEFAULT_DIM.to_owned(),
            space: None,
            frame: DEFAULT_FRAME.to_owned(),
        }
    }

    /// 构造附着空间内的局部位置（参考系标识默认 `"space:<id>"`）。
    #[must_use]
    pub fn in_space(dim: impl Into<String>, space_id: u32) -> Self {
        Self {
            dim: dim.into(),
            space: Some(space_id),
            frame: space_frame_id(space_id),
        }
    }

    /// 构造显式指定参考系标识的位置。
    #[must_use]
    pub fn with_frame(
        dim: impl Into<String>,
        space: Option<u32>,
        frame: impl Into<String>,
    ) -> Self {
        Self {
            dim: dim.into(),
            space,
            frame: frame.into(),
        }
    }

    /// 是否位于普通世界默认位置。
    #[must_use]
    pub fn is_overworld(&self) -> bool {
        self.space.is_none() && self.dim == DEFAULT_DIM && self.frame == DEFAULT_FRAME
    }

    /// 判断两个位置是否属于同一维度、同一空间与同一参考系。
    #[must_use]
    pub fn same_space(&self, other: &Self) -> bool {
        self.dim == other.dim && self.space == other.space && self.frame == other.frame
    }
}

/// 生成附着空间的默认参考系标识。
#[must_use]
pub fn space_frame_id(space_id: u32) -> String {
    format!("space:{space_id}")
}
