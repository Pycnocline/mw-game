//! 废料焚烧内容组：可燃废料热值表、焚烧炉效率与输出上限、灰的累计规则。
//!
//! 能量单位为“单位”，固体按“份”、液体按毫升计量，全部整数运算，只依赖调用方给出的
//! 数量，不读时钟。同样输入得到同样结果。

/// 焚烧炉登记 id。
pub const INCINERATOR_ID: &str = "base:incinerator_t1";
/// 大型焚烧炉控制器登记 id。
pub const LARGE_CONTROLLER_ID: &str = "base:incinerator_large_controller_t3";
/// 大型焚烧炉内衬登记 id。
pub const LARGE_LINER_ID: &str = "base:incinerator_large_liner_t3";
/// 灰登记 id。
pub const ASH_ID: &str = "base:ash";
/// 耐火砖登记 id。
pub const FIREBRICK_ID: &str = "base:firebrick";
/// 每燃烧多少份固体废料产 1 份灰。
pub const SOLIDS_PER_ASH: u64 = 10;

/// 焚烧设备的数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// 设备登记 id。
    pub id: &'static str,
    /// 能级。
    pub tier: u8,
    /// 每个发电口的输出上限（单位/秒）。
    pub cap_per_port: u64,
    /// 效率（百分比）。
    pub efficiency_pct: u64,
}

/// 焚烧炉：输出上限 30，效率 40%。
pub const INCINERATOR: Spec = Spec {
    id: INCINERATOR_ID,
    tier: 1,
    cap_per_port: 30,
    efficiency_pct: 40,
};
/// 大型焚烧炉：每个发电口 270，效率 55%。
pub const LARGE_INCINERATOR: Spec = Spec {
    id: LARGE_CONTROLLER_ID,
    tier: 3,
    cap_per_port: 270,
    efficiency_pct: 55,
};

/// 废料形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// 固体，按份计量，计入灰。
    Solid,
    /// 液体，按毫升计量，不产灰。
    Liquid,
}

/// 一种可燃废料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waste {
    /// 登记 id。
    pub id: &'static str,
    /// 形态。
    pub form: Form,
    /// 热值（单位），对应 `per` 个计量量。
    pub heat: u64,
    /// 热值对应的计量量：固体 1 份，液体 100 毫升。
    pub per: u64,
}

/// 可燃废料表。不在表内的物品或流体一律拒收。
pub const WASTES: [Waste; 5] = [
    Waste {
        id: "base:straw",
        form: Form::Solid,
        heat: 80,
        per: 1,
    },
    Waste {
        id: "base:tar_residue",
        form: Form::Solid,
        heat: 300,
        per: 1,
    },
    Waste {
        id: "base:plastic_scrap",
        form: Form::Solid,
        heat: 600,
        per: 1,
    },
    Waste {
        id: "base:sludge_cake",
        form: Form::Solid,
        heat: 200,
        per: 1,
    },
    Waste {
        id: "base:waste_solvent",
        form: Form::Liquid,
        heat: 200,
        per: 100,
    },
];

/// 焚烧失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnError {
    /// 不是可燃废料，接受口拒收。
    NotCombustible,
    /// 没有发电口，无法输出。
    NoPort,
}

/// 按登记 id 查可燃废料，非可燃返回 `None`。
pub fn waste(id: &str) -> Option<Waste> {
    WASTES.iter().copied().find(|w| w.id == id)
}

/// 设备在 `ports` 个发电口下的输出上限（单位/秒）。
pub fn output_cap(spec: Spec, ports: u64) -> u64 {
    spec.cap_per_port.saturating_mul(ports)
}

/// 燃烧 `amount`（固体份数或液体毫升数）得到的电量，按总量向下取整。
pub fn energy_units(spec: Spec, w: Waste, amount: u64) -> u64 {
    let n = u128::from(w.heat) * u128::from(spec.efficiency_pct) * u128::from(amount);
    crate::bounded(n / (100 * u128::from(w.per)))
}

/// 一次燃烧的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// 发电量（单位）。
    pub energy_units: u64,
    /// 满负载烧完所需毫秒，向上取整。
    pub ms: u64,
    /// 本次出灰份数。
    pub ash: u64,
    /// 尚未凑满 10 份的固体计数，随存档保存。
    pub ash_carry: u64,
}

/// 在 `ports` 个发电口、满负载下烧 `amount` 个计量量的废料，`ash_carry` 为此前累计的固体份数。
pub fn burn(
    spec: Spec,
    ports: u64,
    id: &str,
    amount: u64,
    ash_carry: u64,
) -> Result<Run, BurnError> {
    let w = waste(id).ok_or(BurnError::NotCombustible)?;
    let cap = output_cap(spec, ports);
    if cap == 0 {
        return Err(BurnError::NoPort);
    }
    let energy = energy_units(spec, w, amount);
    let solids = if w.form == Form::Solid { amount } else { 0 };
    let total = ash_carry + solids;
    Ok(Run {
        energy_units: energy,
        ms: crate::bounded((u128::from(energy) * 1_000).div_ceil(u128::from(cap))),
        ash: total / SOLIDS_PER_ASH,
        ash_carry: total % SOLIDS_PER_ASH,
    })
}
