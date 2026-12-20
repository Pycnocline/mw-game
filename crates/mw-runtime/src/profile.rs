//! 世界配置：每个世界在创建时选定的类型，随存档元数据保存。
//! 同一份底座可以同时存在稳定世界、测试世界、资源世界等多种世界，各自带不同的模拟模式、
//! 启用的玩法包和生成预设。本模块只含纯数据和文本编解码，不认识任何具体玩法。

use std::collections::BTreeSet;

/// 存档元数据 `records` 里保存配置的键。
pub const RECORD_KEY: &str = "profile";

/// 模拟模式。只决定怎么执行，同一规则下两种模式结果一致；
/// 一旦某个模块的测试规则会让结果不同，该规则必须只在 `Test` 下启用。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SimMode {
    /// 稳定：单线程、分区关闭，已验证的规则。
    #[default]
    Stable,
    /// 测试：按区域分区并行，并启用尚在验证的新规则。
    Test,
}

impl SimMode {
    /// 存档里的写法。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Test => "test",
        }
    }
    /// 是否开启区域分区并行。
    pub const fn sharded(self) -> bool {
        matches!(self, Self::Test)
    }
}

/// 一个世界的类型。`id` 稳定且全局唯一，如 `base:stable`、`base:test`，玩法包可以登记自己的。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldProfile {
    /// 配置标识，用于显示与迁移。
    pub id: String,
    /// 模拟模式。
    pub sim: SimMode,
    /// 启用的玩法包标识。空表示只有底座。
    pub packs: BTreeSet<String>,
}

impl WorldProfile {
    /// 稳定世界：现有规则，不启用实验功能。
    pub fn stable() -> Self {
        Self::named("base:stable", SimMode::Stable)
    }
    /// 测试世界：开分区并行与实验规则。不保证能回到稳定世界。
    pub fn test() -> Self {
        Self::named("base:test", SimMode::Test)
    }
    /// 以标识和模拟模式建立，其余取默认。
    pub fn named(id: &str, sim: SimMode) -> Self {
        Self {
            id: id.into(),
            sim,
            packs: BTreeSet::new(),
        }
    }
    /// 内置配置的查找。未知标识返回 `None`，由调用方决定是否拒绝。
    pub fn builtin(id: &str) -> Option<Self> {
        match id {
            "base:stable" => Some(Self::stable()),
            "base:test" => Some(Self::test()),
            _ => None,
        }
    }

    /// 编码为一行文本：`标识 sim=… packs=a,b`。生成预设已下沉为主维度定义，不再写入。
    pub fn encode(&self) -> String {
        let packs: Vec<&str> = self.packs.iter().map(String::as_str).collect();
        format!(
            "{} sim={} packs={}",
            self.id,
            self.sim.as_str(),
            packs.join(",")
        )
    }

    /// 解码。缺项取默认值；模拟模式、字段名无法识别时报错，不静默降级为稳定。
    pub fn decode(text: &str) -> Result<Self, String> {
        Self::decode_legacy(text).map(|(p, _)| p)
    }

    /// 同 [`decode`](Self::decode)，并返回旧档里的 `preset=` 值（空值视为没有）。
    /// 旧键继续接受，调用方把它当作主维度的生成预设，不再属于世界配置。
    pub fn decode_legacy(text: &str) -> Result<(Self, Option<String>), String> {
        let mut legacy = None;
        let mut parts = text.split_ascii_whitespace();
        let id = parts.next().ok_or("世界配置为空")?;
        let mut out = Self::named(id, SimMode::Stable);
        for part in parts {
            let (key, value) = part.split_once('=').ok_or("世界配置字段格式错误")?;
            match key {
                "sim" => {
                    out.sim = match value {
                        "stable" => SimMode::Stable,
                        "test" => SimMode::Test,
                        other => return Err(format!("未知的模拟模式 {other}")),
                    }
                }
                "packs" => {
                    out.packs = value
                        .split(',')
                        .filter(|p| !p.is_empty())
                        .map(String::from)
                        .collect()
                }
                "preset" => legacy = Some(value.to_owned()).filter(|v| !v.is_empty()),
                other => return Err(format!("未知的世界配置字段 {other}")),
            }
        }
        Ok((out, legacy))
    }
}

impl Default for WorldProfile {
    fn default() -> Self {
        Self::stable()
    }
}
