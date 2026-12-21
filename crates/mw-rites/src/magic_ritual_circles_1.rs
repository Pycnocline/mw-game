//! 法阵与仪式组（一）：法阵半径与阶、仪式声明与启动、供奉台、谐场回涌冷却、熬釜配药。
//! 仪式的储量成本、供奉物清单登记册没有给出，由调用方传入。纯整数，时间由宿主传入。

use crate::{add_mod, check_circle, EnvAltar, Mod, RiteError, RiteState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 三种法阵：标识、半径、所需阶。
pub const CIRCLES: [(&str, u32, u8); 3] = [
    ("base:ritual_circle_r3", 3, 1),
    ("base:ritual_circle_r5", 5, 2),
    ("base:ritual_circle_r7", 7, 3),
];

/// 一种仪式的声明。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RitualDecl {
    /// 登记册标识。
    pub id: &'static str,
    /// 所需法阵阶（一至三）。
    pub tier: u8,
}

/// 本组八种仪式。
pub const RITUALS: [RitualDecl; 8] = [
    RitualDecl {
        id: "base:ritual_growth",
        tier: 1,
    },
    RitualDecl {
        id: "base:ritual_calm",
        tier: 1,
    },
    RitualDecl {
        id: "base:ritual_irrigate",
        tier: 1,
    },
    RitualDecl {
        id: "base:ritual_refill",
        tier: 2,
    },
    RitualDecl {
        id: "base:ritual_attune",
        tier: 2,
    },
    RitualDecl {
        id: "base:ritual_tempo",
        tier: 2,
    },
    RitualDecl {
        id: "base:ritual_harvest_boost",
        tier: 3,
    },
    RitualDecl {
        id: "base:ritual_field_echo",
        tier: 3,
    },
];

/// 每座法阵至多的供奉台数（提议）。
pub const MAX_STANDS: u32 = 4;
/// 安宁：范围内不刷新敌对生物的时长，10 分钟（提议）。
pub const CALM_MS: u64 = 600_000;
/// 催工：加速时长，60 秒（提议）。
pub const TEMPO_MS: u64 = 60_000;
/// 催工：加工速度提升的百分点（提议）。
pub const TEMPO_PCT: u32 = 10;
/// 谐场回涌：回补上限的百分点（提议）。
pub const ECHO_PCT: u32 = 25;
/// 谐场回涌：同区冷却，30 分钟（提议）。
pub const ECHO_COOLDOWN_MS: u64 = 1_800_000;
/// 熬釜容量（点）。
pub const CAULDRON_CAP: u32 = 6;

/// 按标识查仪式声明。
pub fn ritual_decl(id: &str) -> Option<&'static RitualDecl> {
    RITUALS.iter().find(|r| r.id == id)
}

/// 启动前的预览：环境祭台缺的储量，以及缺的供奉物（物品，缺口）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// 成本。
    pub cost: u32,
    /// 储量缺口，足够时为 0。
    pub missing_env: u32,
    /// 供奉物缺口，按物品标识升序。
    pub missing_offerings: Vec<(String, u32)>,
}

/// 只读预览成本与缺项，不扣任何东西。
pub fn preview(
    altar: &EnvAltar,
    cost: u32,
    have: &BTreeMap<String, u32>,
    need: &[(String, u32)],
) -> Preview {
    let mut gap: BTreeMap<String, u32> = BTreeMap::new();
    for (item, n) in need {
        *gap.entry(item.clone()).or_default() += n;
    }
    let missing_offerings = gap
        .into_iter()
        .filter_map(|(item, n)| {
            let short = n.saturating_sub(have.get(&item).copied().unwrap_or(0));
            (short > 0).then_some((item, short))
        })
        .collect();
    Preview {
        cost,
        missing_env: cost.saturating_sub(altar.cur()),
        missing_offerings,
    }
}

/// 启动仪式：先核对法阵阶、供奉台数、储量与供奉物，全部满足才一次扣除；失败不扣任何东西。
pub fn launch(
    altar: &mut EnvAltar,
    radius: u32,
    ritual: &str,
    cost: u32,
    stands: u32,
    have: &mut BTreeMap<String, u32>,
    need: &[(String, u32)],
) -> Result<(), RiteError> {
    let decl = ritual_decl(ritual).ok_or_else(|| RiteError::Refused("未知仪式".into()))?;
    check_circle(radius, decl.tier)?;
    if stands > MAX_STANDS {
        return Err(RiteError::OverLimit("每座法阵至多 4 座供奉台".into()));
    }
    let p = preview(altar, cost, have, need);
    if p.missing_env > 0 {
        return Err(RiteError::Insufficient(p.missing_env));
    }
    if !p.missing_offerings.is_empty() {
        return Err(RiteError::Refused("供奉物不足".into()));
    }
    altar.spend(cost)?;
    for (item, n) in need {
        if let Some(c) = have.get_mut(item) {
            *c -= n;
        }
    }
    Ok(())
}

/// 催工生效期间的加工耗时（毫秒），向上取整。
pub fn tempo_time_ms(base_ms: u64) -> u64 {
    (base_ms * 100).div_ceil(u64::from(100 + TEMPO_PCT))
}

/// 一个谐场区的“谐场回涌”冷却状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldEcho {
    last_ms: Option<u64>,
}
impl RiteState for FieldEcho {
    fn valid(&self) -> bool {
        true
    }
}
impl FieldEcho {
    /// 回补谐场：当前值立即增加上限的 25%（不超过上限），返回新当前值；冷却内拒绝。
    pub fn restore(&mut self, now_ms: u64, cur: u32, cap: u32) -> Result<u32, RiteError> {
        if self
            .last_ms
            .is_some_and(|t| now_ms.saturating_sub(t) < ECHO_COOLDOWN_MS)
        {
            return Err(RiteError::Refused("同一区 30 分钟内至多一次".into()));
        }
        self.last_ms = Some(now_ms);
        let gain = (u64::from(cap) * u64::from(ECHO_PCT) / 100) as u32;
        Ok(cur.saturating_add(gain).min(cap))
    }
}

/// 熬釜基料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// 速作。
    Swift,
    /// 轻足。
    Light,
    /// 坚韧。
    Hardy,
    /// 明视。
    Keen,
    /// 巧手。
    Deft,
}
impl Base {
    /// 基料物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Swift => "base:brew_base_swift",
            Self::Light => "base:brew_base_light",
            Self::Hardy => "base:brew_base_hardy",
            Self::Keen => "base:brew_base_keen",
            Self::Deft => "base:brew_base_deft",
        }
    }
    /// 产出药剂标识。
    pub fn potion_id(self) -> &'static str {
        match self {
            Self::Swift => "base:potion_swift",
            Self::Light => "base:potion_light",
            Self::Hardy => "base:potion_hardy",
            Self::Keen => "base:potion_keen",
            Self::Deft => "base:potion_deft",
        }
    }
}

/// 巧手药效：手工制作耗时 −20%，向上取整。
pub fn deft_craft_ms(base_ms: u64) -> u64 {
    (base_ms * 80).div_ceil(100)
}

/// 熬好的药剂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Potion {
    /// 基料。
    pub base: Base,
    /// 时长倍数，每个延时 ×2。
    pub duration_mult: u32,
    /// 强度加值，每个增强 +1。
    pub strength_bonus: u32,
    /// 是否变为范围效果。
    pub area: bool,
    /// 出瓶数，一次 1 瓶（提议）。
    pub bottles: u32,
}

/// 一锅正在熬的药：一个基料加若干修饰，无失败。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brew {
    base: Option<Base>,
    used: u32,
    extend: u32,
    amplify: u32,
    spread: bool,
}
impl Brew {
    /// 空釜。
    pub fn new() -> Self {
        Self::default()
    }
    /// 已占用点数。
    pub fn used(&self) -> u32 {
        self.used
    }
    /// 放入基料（占 2 点），一锅只能一个。
    pub fn set_base(&mut self, b: Base) -> Result<(), RiteError> {
        if self.base.is_some() {
            return Err(RiteError::Full("一锅只能放一个基料".into()));
        }
        self.used = add_mod(self.used, Mod::Base)?;
        self.base = Some(b);
        Ok(())
    }
    /// 加修饰：延时占 1 点，增强、扩散占 2 点；需先放基料，超出容量拒绝且不改变釜内状态。
    pub fn add(&mut self, m: Mod) -> Result<(), RiteError> {
        if self.base.is_none() || m == Mod::Base {
            return Err(RiteError::Refused("先放基料，再加修饰".into()));
        }
        self.used = add_mod(self.used, m)?;
        match m {
            Mod::Delay => self.extend += 1,
            Mod::Boost => self.amplify += 1,
            _ => self.spread = true,
        }
        Ok(())
    }
    /// 出药；没有基料不能出。
    pub fn finish(&self) -> Result<Potion, RiteError> {
        let base = self
            .base
            .ok_or_else(|| RiteError::Refused("没有基料".into()))?;
        Ok(Potion {
            base,
            duration_mult: 1 << self.extend,
            strength_bonus: self.amplify,
            area: self.spread,
            bottles: 1,
        })
    }
}
