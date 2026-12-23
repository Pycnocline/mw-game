//! 生质祭坛核心存档层读写的全部字段，以及读档时的校验。

use crate::life_core::{Job, LifeCore, LIFE_RECIPES};
use mw_runtime::sites::world_link::Outbox;
use std::collections::BTreeMap;

/// 存档层读写的全部字段。
pub(crate) struct Parts {
    pub tier: u8,
    pub runes: (u8, u8),
    pub stored_milli: u64,
    pub wait_ms: u64,
    pub job: Option<(u8, u64)>,
    pub input: Option<(String, u32)>,
    pub out: BTreeMap<String, u32>,
    pub outbox: Outbox,
}

impl LifeCore {
    pub(crate) fn parts(&self) -> Parts {
        Parts {
            tier: self.tier,
            runes: self.runes,
            stored_milli: self.stored_milli,
            wait_ms: self.wait_ms,
            job: self.job.map(|j| (j.recipe as u8, j.milli)),
            input: self.input.clone(),
            out: self.out.clone(),
            outbox: self.outbox.clone(),
        }
    }

    pub(crate) fn from_parts(p: Parts) -> Result<Self, String> {
        const BAD: &str = "祭坛核心存档无效";
        let slots = if p.tier == 2 { 8 } else { 0 };
        if !(1..=2).contains(&p.tier) || u32::from(p.runes.0) + u32::from(p.runes.1) > slots {
            return Err(BAD.into());
        }
        let job = match p.job {
            None => None,
            Some((recipe, milli)) => {
                let recipe = usize::from(recipe);
                let need = LIFE_RECIPES.get(recipe).ok_or(BAD)?.2;
                if milli >= u64::from(need) * 1_000 {
                    return Err(BAD.into());
                }
                Some(Job { recipe, milli })
            }
        };
        let core = Self {
            tier: p.tier,
            runes: p.runes,
            stored_milli: p.stored_milli,
            input: p.input,
            job,
            out: p.out,
            outbox: p.outbox,
            wait_ms: p.wait_ms,
        };
        if core.stored_milli > core.cap_milli() {
            return Err(BAD.into());
        }
        Ok(core)
    }
}
