//! 铭刻附魔校验与编解码错误类型。

use crate::types::MutexGroup;
use std::fmt;

/// 铭刻校验或编解码失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnchantError {
    /// 未知词条 ID。
    UnknownEnchant(String),
    /// 词条不适用于当前装备部位。
    IncompatibleTarget {
        /// 词条 ID。
        id: String,
    },
    /// 词条等级非法（0 或高于上限）。
    InvalidLevel {
        /// 词条 ID。
        id: String,
        /// 给出的等级。
        level: u8,
    },
    /// 与已有词条处于同一互斥组。
    MutexConflict {
        /// 互斥组。
        group: MutexGroup,
        /// 已有词条 ID。
        existing: String,
        /// 待写入词条 ID。
        incoming: String,
    },
    /// 超出装备词条容量上限。
    CapacityExceeded {
        /// 需要容量。
        used: u8,
        /// 允许容量。
        limit: u8,
    },
    /// 超出常规或禁忌词条数量硬上限。
    EntryLimitExceeded {
        /// 是否为禁忌刻痕上限。
        curse: bool,
    },
    /// 净化 `curse_unstable` 会导致当前词条超出基础容量。
    CapacityRollback {
        /// 当前占用容量。
        used: u8,
        /// 净化后的基础容量。
        base_limit: u8,
    },
    /// 拓印次数已达上限（`imprints_used >= 2`）。
    ImprintLimitReached,
    /// 同级升阶条件不满足（缺条目、等级不等或已满级）。
    CannotUpgrade {
        /// 词条 ID。
        id: String,
    },
    /// 源物品缺少指定词条。
    EntryMissing(String),
    /// 重复词条 ID。
    DuplicateEntry(String),
    /// 不可堆叠要求未满足（仅 `max_stack == 1` 或卷轴可写 `ench.v1`）。
    StackableItemRejected,
    /// 二进制编码格式损坏。
    MalformedEncoding(&'static str),
}

impl fmt::Display for EnchantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEnchant(id) => write!(f, "未知词条：{id}"),
            Self::IncompatibleTarget { id } => write!(f, "词条 {id} 不适用于该装备"),
            Self::InvalidLevel { id, level } => write!(f, "词条 {id} 等级 {level} 无效"),
            Self::MutexConflict {
                existing, incoming, ..
            } => write!(f, "词条 {incoming} 与 {existing} 互斥"),
            Self::CapacityExceeded { used, limit } => {
                write!(f, "词条容量超出上限（{used}/{limit}）")
            }
            Self::EntryLimitExceeded { curse } => {
                if *curse {
                    f.write_str("每件装备最多携带 1 条禁忌刻痕")
                } else {
                    f.write_str("每件装备最多携带 4 条常规词条")
                }
            }
            Self::CapacityRollback { used, base_limit } => {
                write!(
                    f,
                    "当前占用容量 {used} 超过基础容量 {base_limit}，无法净化易散铭印"
                )
            }
            Self::ImprintLimitReached => f.write_str("该装备已达拓印上限（2/2）"),
            Self::CannotUpgrade { id } => write!(f, "词条 {id} 无法同级升阶"),
            Self::EntryMissing(id) => write!(f, "未找到词条：{id}"),
            Self::DuplicateEntry(id) => write!(f, "重复词条：{id}"),
            Self::StackableItemRejected => f.write_str("仅不可堆叠装备或铭文卷轴可写入铭刻数据"),
            Self::MalformedEncoding(why) => write!(f, "铭刻数据编码损坏：{why}"),
        }
    }
}

impl std::error::Error for EnchantError {}
