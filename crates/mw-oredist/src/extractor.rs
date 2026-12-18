//! 萃取塔的轮次成分。只有完整勘测的类型参与，介质只加强已有成分。
use crate::{Kind, Part};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepKind {
    pub name: String,
    pub comp: Vec<Part>,
}

impl From<&Kind> for DepKind {
    fn from(k: &Kind) -> Self {
        Self {
            name: k.id.clone(),
            comp: k.parts().cloned().collect(),
        }
    }
}

pub fn round(kinds: &[DepKind], full_comp: &[bool], boost: Option<&str>) -> Vec<Part> {
    let mut result: Vec<Part> = vec![];
    for (kind, &full) in kinds.iter().zip(full_comp) {
        if !full {
            continue;
        }
        for (id, w) in &kind.comp {
            if *w == 0 {
                continue;
            }
            if let Some((_, sum)) = result.iter_mut().find(|(name, _)| name == id) {
                *sum = sum.saturating_add(*w);
            } else {
                result.push((id.clone(), *w));
            }
        }
    }
    if let Some((_, sum)) = result
        .iter_mut()
        .find(|(name, _)| Some(name.as_str()) == boost)
    {
        *sum = sum.saturating_add(5);
    }
    result
}

pub fn blocks_by(tier: u8, t_ms: u64) -> u64 {
    match tier {
        6 => t_ms / 2000,
        7 => t_ms / 1000,
        _ => 0,
    }
}

pub fn medium_milli(blocks: u64) -> u64 {
    blocks.saturating_mul(100)
}
