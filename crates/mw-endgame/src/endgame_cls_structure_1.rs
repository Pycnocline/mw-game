//! 终局结构件（一）：解析炉的成形与读数、恒星熔炉的环、舱与存档、总览屏。
//!
//! 方块标识到规则的映射：本模块只认标识并回答“能不能成形、舱能不能工作、读数是多少”，
//! 真正的推进仍用 [`crate::resolver`]、[`crate::star_core`]、[`crate::star_forge`]。整数、无时钟。

use crate::archive::Collector;
use crate::catalyst::Forge as CatalystForge;
use crate::resolver::{Batch, Resolver, Rings};
use crate::star_core::{Core, CoreSaved, Perks, DIVISOR};
use crate::star_forge::Bay;
use crate::star_upgrades::{Node, Tree};
use crate::vault_tower::{Eta, Tower};
use crate::Key;

/// 解析炉结构等级范围。
pub const RESOLVER_TIERS: std::ops::RangeInclusive<u8> = 3..=7;
/// 每环提供的模块位数。
pub const SLOTS_PER_RING: u32 = 2;
/// 恒星熔炉最多的环数。
pub const MAX_RINGS: u8 = 3;

/// 解析炉成形失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// 没有控制器。
    NoController,
    /// 控制器不止一个。
    ManyControllers,
    /// 外壳等级与控制器不一致。
    ShellTier { want: u8, have: u8 },
    /// 没有压缩环（至少 1 级）。
    NoCompressRing,
    /// 同类环重复，附环种类。
    DuplicateRing(&'static str),
}

/// 成形后的解析炉：结构等级与环级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assembled {
    /// 结构等级，不低于样本等级才能处理。
    pub level: u8,
    /// 三类环级别。
    pub rings: Rings,
}

fn tier_of(id: &str, prefix: &str) -> Option<u8> {
    id.strip_prefix(prefix)?.parse().ok()
}

/// 解析炉控制器标识，等级不在 3 到 7 返回 `None`。
pub fn controller_id(tier: u8) -> Option<String> {
    RESOLVER_TIERS
        .contains(&tier)
        .then(|| format!("base:resolver_controller_t{tier}"))
}

/// 由一座解析炉的全部方块标识检查成形：一个控制器、外壳等级一致、压缩环一个、
/// 时滞环与稳定环至多一个（不装即 0 级）。其他标识（端口等）忽略。
pub fn assemble_resolver(blocks: &[&str]) -> Result<Assembled, BuildError> {
    let mut level = None;
    for b in blocks {
        if let Some(t) = tier_of(b, "base:resolver_controller_t") {
            if level.replace(t).is_some() {
                return Err(BuildError::ManyControllers);
            }
        }
    }
    let level = level
        .filter(|t| RESOLVER_TIERS.contains(t))
        .ok_or(BuildError::NoController)?;
    let mut ring = [None::<u8>; 3];
    for b in blocks {
        if let Some(t) = tier_of(b, "base:resolver_shell_t") {
            if t != level {
                return Err(BuildError::ShellTier {
                    want: level,
                    have: t,
                });
            }
        }
        for (i, name) in ["compress", "lag", "stab"].iter().enumerate() {
            if let Some(l) = tier_of(b, &format!("base:resolver_{name}_ring_t")) {
                if ring[i].replace(l).is_some() {
                    return Err(BuildError::DuplicateRing(name));
                }
            }
        }
    }
    let compress = ring[0].ok_or(BuildError::NoCompressRing)?;
    let rings = Rings::new(compress, ring[1].unwrap_or(0), ring[2].unwrap_or(0))
        .ok_or(BuildError::NoCompressRing)?;
    Ok(Assembled { level, rings })
}

/// 产物出口的容量检查缺口：哪种产物缺多少。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputShort {
    /// 放不下的产物。
    pub item: Key,
    /// 缺的数量。
    pub missing: u32,
}

/// 产物出口按默认保护检查：整批放不下就一件也不出，返回第一个缺口。
pub fn check_output(batch: &Batch, space: impl Fn(Key) -> u32) -> Result<(), OutputShort> {
    for &(item, n) in &batch.products {
        if n > space(item) {
            return Err(OutputShort {
                item,
                missing: n - space(item),
            });
        }
    }
    Ok(())
}

/// 恒星熔炉的舱种类，含提议的终局合成舱。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BayKind {
    /// 熔炼舱。
    Smelt,
    /// 熔融舱。
    Molten,
    /// 等离子舱。
    Plasma,
    /// 终局合成舱（提议）。
    Final,
}

/// 舱不能工作的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BayBlocked {
    /// 燃烧档不够，附要求的档。
    NeedLevel(u8),
    /// 终局配方许可没开放。
    NeedLicense,
}

impl BayKind {
    /// 舱的方块标识。
    pub fn id(self) -> &'static str {
        match self {
            BayKind::Smelt => "base:star_forge_smelt_bay",
            BayKind::Molten => "base:star_forge_molten_bay",
            BayKind::Plasma => "base:star_forge_plasma_bay",
            BayKind::Final => "base:star_forge_final_bay",
        }
    }

    /// 当前燃烧档 `k` 下的并行数；等离子舱要 k ≥ 3，终局合成舱要 k = 5 且已开放许可。
    pub fn parallel(self, k: u8, perks: &Perks, license: bool) -> Result<u32, BayBlocked> {
        match self {
            BayKind::Smelt => Ok(Bay::Smelt.parallel(k, perks)),
            BayKind::Molten => Ok(Bay::Melt.parallel(k, perks)),
            BayKind::Plasma if k < 3 => Err(BayBlocked::NeedLevel(3)),
            BayKind::Plasma => Ok(Bay::Plasma.parallel(k, perks)),
            BayKind::Final if k != 5 => Err(BayBlocked::NeedLevel(5)),
            BayKind::Final if !license => Err(BayBlocked::NeedLicense),
            BayKind::Final => Ok(1),
        }
    }
}

/// 环与舱摆放不合法的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    /// 环块不连续或超过 3 环。
    BadRings,
    /// 底座比模块位多，附模块位数。
    TooManySockets { slots: u32 },
    /// 舱比底座多，附底座数。
    TooManyBays { sockets: u32 },
}

/// 由环块的编号（1 到 3）得环数：必须从 1 起连续。
pub fn ring_count(placed: &[u8]) -> Result<u8, SlotError> {
    let n = placed.iter().copied().max().unwrap_or(0);
    let ok = n <= MAX_RINGS && (1..=n).all(|r| placed.contains(&r));
    if ok {
        Ok(n)
    } else {
        Err(SlotError::BadRings)
    }
}

/// 检查摆放：底座数不超过 `2 × 环数`，舱数不超过底座数（一个底座装一个舱）。
pub fn fit_modules(rings: u8, sockets: u32, bays: u32) -> Result<(), SlotError> {
    let slots = SLOTS_PER_RING * rings as u32;
    if sockets > slots {
        return Err(SlotError::TooManySockets { slots });
    }
    if bays > sockets {
        return Err(SlotError::TooManyBays { sockets });
    }
    Ok(())
}

/// 热锭出口的去向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// 冷却位。
    CoolingSlot,
    /// 普通仓库。
    Warehouse,
}

/// 高温锭只能送入冷却位，送去别处被拒绝。
pub fn route_hot_ingot(dest: Dest) -> bool {
    dest == Dest::CoolingSlot
}

/// 恒星核心控制器的存档：燃烧档、余量与星痕进度（核心状态 + 已买节点）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreSave {
    /// 核心的燃烧档、库存、累加器与里程碑计数。
    pub core: CoreSaved,
    /// 已买节点，按购买顺序。
    pub nodes: Vec<Node>,
    /// 是否已建成等离子舱。
    pub plasma_built: bool,
}

/// 抓取存档。
pub fn save_core(core: &Core, tree: &Tree) -> CoreSave {
    CoreSave {
        core: core.save(),
        nodes: tree.owned().to_vec(),
        plasma_built: tree.plasma_built,
    }
}

/// 读档：按购买顺序重放节点（前置自然满足），点数视为足够。
pub fn load_core(s: &CoreSave) -> (Core, Tree) {
    let mut core = Core::new();
    core.load(s.core);
    let mut tree = Tree::default();
    tree.plasma_built = s.plasma_built;
    for &n in &s.nodes {
        let _ = tree.buy(n, u64::MAX);
    }
    (core, tree)
}

/// 核心还能烧多少毫秒（含最后不足一份的余量），熄火为 `None`；与 [`Core::burn`] 的熄火时刻一致。
pub fn fuel_left_ms(core: &Core, perks: &Perks) -> Option<u64> {
    let k = core.level() as u64;
    let rate = 10 * k * k * (100 - perks.fuel_saving_pct.min(100) as u64);
    if !core.lit() || rate == 0 {
        return None;
    }
    Some(((core.stock() + 1) * DIVISOR - core.acc()).div_ceil(rate) - 1)
}

/// 终局总览屏的一页读数（提议）：只读，不改任何状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overview {
    /// 燃料还能烧的毫秒数，熄火为 `None`。
    pub fuel_left_ms: Option<u64>,
    /// 催化液库存，毫升。
    pub catalyst_ml: u64,
    /// 残液库存，毫升。
    pub residue_ml: u64,
    /// 储能塔存量，单位。
    pub tower_units: u64,
    /// 储能塔充满或耗尽时刻。
    pub tower_eta: Eta,
    /// 微粒收集器当前份的进度，毫秒（单元·毫秒）。
    pub particle_ms: u64,
    /// 解析炉在制批次进度，千分之几，没有在制批次为 `None`。
    pub resolver_permille: Option<u32>,
}

/// 汇总五类结构的读数；`input`、`demand` 为储能塔当前每秒输入与被要求的输出。
pub fn overview(
    (core, perks): (&Core, &Perks),
    cat: &CatalystForge,
    (tower, input, demand): (&Tower, u64, u64),
    collector: &Collector,
    resolver: &Resolver,
) -> Overview {
    Overview {
        fuel_left_ms: fuel_left_ms(core, perks),
        catalyst_ml: cat.catalyst_ml,
        residue_ml: cat.residue_ml,
        tower_units: tower.stored_units(),
        tower_eta: tower.eta(input, demand),
        particle_ms: collector.progress_ms(),
        resolver_permille: resolver
            .active()
            .map(|a| (a.progress_ms as u64 * 1000 / a.rings.batch_ms() as u64) as u32),
    }
}
