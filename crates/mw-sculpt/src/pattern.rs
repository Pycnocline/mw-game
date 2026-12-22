//! 方块解析、加权随机模式与替换遮罩。
//!
//! 模式采样使用基于坐标的确定性整数哈希，不依赖外部随机数或墙钟。

use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

use crate::world_ops::SculptError;

/// 按名称解析方块；`"air"` 与 `"base:air"` 恒返回 [`AIR`]，无命名空间时回退尝试 `base:` 前缀。
pub fn resolve_block(reg: &dyn BlockRegistry, name: &str) -> Option<BlockId> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed == "air" || trimmed == "base:air" {
        return Some(AIR);
    }
    reg.lookup(trimmed).or_else(|| {
        if trimmed.contains(':') {
            None
        } else {
            reg.lookup(&format!("base:{trimmed}"))
        }
    })
}

/// 按权重混合的方块填充模式，如 `"stone"` 或 `"70%stone,30%cobblestone"`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    entries: Vec<(u32, BlockId)>,
    total_weight: u64,
}

impl Pattern {
    /// 构造单一方块模式。
    pub fn single(id: BlockId) -> Self {
        Self {
            entries: vec![(1, id)],
            total_weight: 1,
        }
    }

    /// 解析加权方块模式字符串。
    ///
    /// 逗号分隔条目；省略 `%` 时该条目权重为 `1`。拒绝空串、零权重、非法数字与未知方块。
    pub fn parse(reg: &dyn BlockRegistry, spec: &str) -> Result<Self, SculptError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(SculptError::InvalidParam("pattern cannot be empty".into()));
        }
        let mut entries = Vec::new();
        let mut total_weight = 0u64;
        for raw in trimmed.split(',') {
            let item = raw.trim();
            if item.is_empty() {
                return Err(SculptError::InvalidParam(format!(
                    "empty entry in pattern: {spec}"
                )));
            }
            let (weight, name) = if let Some((w_str, n_str)) = item.split_once('%') {
                let w_trim = w_str.trim();
                let w: u32 = w_trim.parse().map_err(|_| {
                    SculptError::InvalidParam(format!("invalid weight '{w_trim}' in pattern"))
                })?;
                if w == 0 {
                    return Err(SculptError::InvalidParam(
                        "pattern weight must be greater than zero".into(),
                    ));
                }
                (w, n_str.trim())
            } else {
                (1u32, item)
            };
            let id = resolve_block(reg, name).ok_or_else(|| {
                SculptError::InvalidParam(format!("unknown block '{name}' in pattern"))
            })?;
            total_weight = total_weight
                .checked_add(u64::from(weight))
                .ok_or_else(|| SculptError::InvalidParam("pattern weight overflow".into()))?;
            entries.push((weight, id));
        }
        Ok(Self {
            entries,
            total_weight,
        })
    }

    /// 内部加权条目列表 `(weight, block_id)`。
    pub fn entries(&self) -> &[(u32, BlockId)] {
        &self.entries
    }

    /// 总权重。
    pub fn total_weight(&self) -> u64 {
        self.total_weight
    }

    /// 按坐标确定性抽取一个方块。
    pub fn pick(&self, pos: BlockPos) -> BlockId {
        if self.entries.len() == 1 {
            return self.entries[0].1;
        }
        let mut slot = hash_pos(pos) % self.total_weight;
        for &(w, id) in &self.entries {
            let w64 = u64::from(w);
            if slot < w64 {
                return id;
            }
            slot -= w64;
        }
        self.entries[self.entries.len() - 1].1
    }
}

/// 方块匹配遮罩，用于过滤替换目标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mask {
    /// 匹配任意方块（含空气）。
    Any,
    /// 匹配所有非空气方块。
    NonAir,
    /// 仅匹配列出的方块。
    Only(Vec<BlockId>),
    /// 匹配不在列表内的方块。
    Not(Vec<BlockId>),
}

impl Mask {
    /// 解析遮罩字符串：`*`/`any`、`!air`、`a,b`、`!a,b`。
    pub fn parse(reg: &dyn BlockRegistry, spec: &str) -> Result<Self, SculptError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(SculptError::InvalidParam("mask cannot be empty".into()));
        }
        if trimmed == "*" || trimmed.eq_ignore_ascii_case("any") {
            return Ok(Self::Any);
        }
        let (negated, list) = match trimmed.strip_prefix('!') {
            Some(rest) => (true, rest.trim()),
            None => (false, trimmed),
        };
        if list.is_empty() {
            return Err(SculptError::InvalidParam(format!("invalid mask: {spec}")));
        }
        let mut ids = Vec::new();
        for raw in list.split(',') {
            let name = raw.trim();
            if name.is_empty() {
                return Err(SculptError::InvalidParam(format!(
                    "empty entry in mask: {spec}"
                )));
            }
            let id = resolve_block(reg, name).ok_or_else(|| {
                SculptError::InvalidParam(format!("unknown block '{name}' in mask"))
            })?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        if negated {
            if ids.len() == 1 && ids[0] == AIR {
                Ok(Self::NonAir)
            } else {
                Ok(Self::Not(ids))
            }
        } else {
            Ok(Self::Only(ids))
        }
    }

    /// 判断方块编号是否满足当前遮罩。
    pub fn matches(&self, id: BlockId) -> bool {
        match self {
            Self::Any => true,
            Self::NonAir => id != AIR,
            Self::Only(list) => list.contains(&id),
            Self::Not(list) => !list.contains(&id),
        }
    }
}

/// 基于 SplitMix64 的纯整数坐标哈希，保证跨平台完全确定。
fn hash_pos(pos: BlockPos) -> u64 {
    let mut z = (pos.x as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((pos.y as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add((pos.z as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
