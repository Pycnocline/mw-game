//! 世界管理面板的公开数据摘要与健康徽标类型。

use crate::draw::Color;
use crate::theme::{ENERGY, GOOD, WARN};

/// 单个世界在标题菜单上的健康徽标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldHealthBadge {
    /// 元数据可读，无 `.corrupt` 隔离文件。
    Healthy,
    /// 元数据可读，存在已被隔离的损坏文件。
    HasCorrupt(usize),
    /// 元数据缺失或无法解析。
    MetaCorrupt,
}

impl WorldHealthBadge {
    /// 徽标显示的简短中文标签。
    pub fn label(&self) -> String {
        match self {
            Self::Healthy => crate::i18n::tr("ui.manage.health.ok"),
            Self::HasCorrupt(n) => {
                crate::i18n::tr_args("ui.manage.health.corrupt", &[("n", &n.to_string())])
            }
            Self::MetaCorrupt => crate::i18n::tr("ui.manage.health.meta"),
        }
    }

    /// 徽标配色。
    pub fn color(&self) -> Color {
        match self {
            Self::Healthy => GOOD,
            Self::HasCorrupt(_) => ENERGY,
            Self::MetaCorrupt => WARN,
        }
    }
}

/// 标题菜单世界列表中的一条存档摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEntry {
    /// 存档目录标识（单段安全名称）。
    pub slug: String,
    /// 展示给玩家的名称。
    pub display_name: String,
    /// 世界种子；元数据损坏时为 `None`。
    pub seed: Option<i64>,
    /// 存档健康状态。
    pub health: WorldHealthBadge,
    /// 有效备份数量。
    pub backup_count: usize,
    /// 可恢复的备份目录名列表（按时间升序，末项为最新）。
    pub backups: Vec<String>,
}
