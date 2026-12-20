//! 客户端与服务端必需玩法包清单不一致时的结构化错误类型。

use super::manifest::SemVer;
use std::fmt;

/// 客户端与服务端必需玩法包清单不一致时的结构化原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequirementMismatch {
    /// 底座版本不匹配（即使玩法包列表为空也必须校验）。
    EngineVersion {
        /// 服务端要求的底座版本。
        expected: SemVer,
        /// 客户端上报的底座版本。
        actual: SemVer,
    },
    /// 客户端缺少服务端必需的玩法包。
    MissingPack {
        /// 缺失的玩法包标识。
        id: String,
        /// 服务端要求的版本。
        expected: SemVer,
    },
    /// 客户端多出了服务端未启用的规则玩法包。
    UnexpectedPack {
        /// 多出的玩法包标识。
        id: String,
        /// 客户端本地版本。
        actual: SemVer,
    },
    /// 同一玩法包的版本不一致。
    VersionMismatch {
        /// 玩法包标识。
        id: String,
        /// 服务端要求的版本。
        expected: SemVer,
        /// 客户端本地版本。
        actual: SemVer,
    },
    /// 玩法包加载顺序与服务端权威顺序不一致。
    OrderMismatch {
        /// 服务端要求的有序标识列表。
        expected: Vec<String>,
        /// 客户端本地的有序标识列表。
        actual: Vec<String>,
    },
    /// 清单摘要校验失败。
    DigestMismatch {
        /// 服务端权威摘要。
        expected: [u8; 32],
        /// 客户端摘要。
        actual: [u8; 32],
    },
}

impl fmt::Display for RequirementMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EngineVersion { expected, actual } => {
                write!(
                    f,
                    "engine version mismatch: server {expected}, client {actual}"
                )
            }
            Self::MissingPack { id, expected } => {
                write!(f, "missing required pack: {id}@{expected}")
            }
            Self::UnexpectedPack { id, actual } => {
                write!(f, "unexpected gameplay pack: {id}@{actual}")
            }
            Self::VersionMismatch {
                id,
                expected,
                actual,
            } => write!(
                f,
                "pack version mismatch for {id}: server {expected}, client {actual}"
            ),
            Self::OrderMismatch { expected, actual } => write!(
                f,
                "pack order mismatch: server [{}], client [{}]",
                expected.join(","),
                actual.join(",")
            ),
            Self::DigestMismatch { .. } => write!(f, "pack requirements digest mismatch"),
        }
    }
}

impl std::error::Error for RequirementMismatch {}
