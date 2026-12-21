//! 指南页分类：十类页面，前五类常开，后五类首次获得对应物品时解锁。

use serde_json::{json, Value};
use std::collections::BTreeSet;

/// 存档里已解锁分类列表的键。
pub const UNLOCK_KEY: &str = "guide_unlocked";

/// 指南页分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageClass {
    /// 物品。
    Items,
    /// 设备。
    Machines,
    /// 机制。
    Mechanics,
    /// 敌对生物。
    Hostile,
    /// 区域。
    Regions,
    /// 工具。
    Tools,
    /// 穿戴。
    Wear,
    /// 建造。
    Building,
    /// 导航。
    Navigation,
    /// 队伍。
    Team,
}

impl PageClass {
    /// 全部十类，按登记册顺序。
    pub const ALL: [PageClass; 10] = [
        Self::Items,
        Self::Machines,
        Self::Mechanics,
        Self::Hostile,
        Self::Regions,
        Self::Tools,
        Self::Wear,
        Self::Building,
        Self::Navigation,
        Self::Team,
    ];

    /// 分片条目标识，如 `base:guide_page_items`。
    pub fn id(self) -> &'static str {
        match self {
            Self::Items => "base:guide_page_items",
            Self::Machines => "base:guide_page_machines",
            Self::Mechanics => "base:guide_page_mechanics",
            Self::Hostile => "base:guide_page_hostile",
            Self::Regions => "base:guide_page_regions",
            Self::Tools => "base:guide_page_tools",
            Self::Wear => "base:guide_page_wear",
            Self::Building => "base:guide_page_building",
            Self::Navigation => "base:guide_page_navigation",
            Self::Team => "base:guide_page_team",
        }
    }

    /// 反查：按条目标识找分类。
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// 是否一开始就可见（前五类）。
    pub fn open_by_default(self) -> bool {
        self < Self::Tools
    }
}

/// 一名玩家已解锁的补充分类（工具、穿戴、建造、导航、队伍）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideUnlocks(BTreeSet<PageClass>);

impl GuideUnlocks {
    /// 首次获得某分类对应的物品时调用；新解锁返回 `true`，已开或常开返回 `false`。
    pub fn on_first_obtained(&mut self, class: PageClass) -> bool {
        !class.open_by_default() && self.0.insert(class)
    }

    /// 该分类现在是否可见。
    pub fn is_open(&self, class: PageClass) -> bool {
        class.open_by_default() || self.0.contains(&class)
    }

    /// 存档文本：只记补充分类的条目标识。
    pub fn to_save(&self) -> String {
        let ids: Vec<&str> = self.0.iter().map(|c| c.id()).collect();
        json!({ UNLOCK_KEY: ids }).to_string()
    }

    /// 读档：常开分类与未知标识被忽略；文本损坏时得到空集。
    pub fn from_save(text: &str) -> Self {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let set = v[UNLOCK_KEY]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| PageClass::from_id(s.as_str()?))
            .filter(|c| !c.open_by_default())
            .collect();
        Self(set)
    }
}

/// 构建检查：返回没有被任何页面关联的设备标识，保持输入顺序。
/// 每个主线设备至少被一页关联，非空即应给出构建警告。
pub fn unlinked_machines(links: &[Vec<String>], machines: &[String]) -> Vec<String> {
    machines
        .iter()
        .filter(|m| !links.iter().any(|page| page.contains(m)))
        .cloned()
        .collect()
}
