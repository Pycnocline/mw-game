//! 燃料发电机内容组：把登记册 id 映射到已有的发电机预设与燃料表。
//!
//! 只做 id 到预设的查表与整数换算，运行规则仍由 `generator` 与 `fuel` 承担。

use crate::{
    bounded, heat_of, milli_heat, Burn, Fuel, GenSpec, Generator, Mu, FUEL_GEN_T2, GAS_GEN_T1,
    LARGE_COMBUSTOR_PORT,
};

/// 二级燃烧发电机的登记 id。
pub const GENERATOR_T2_ID: &str = "base:generator_t2";
/// 燃气发电机的登记 id。
pub const GAS_GENERATOR_T1_ID: &str = "base:gas_generator_t1";
/// 大型燃烧室控制器的登记 id。
pub const COMBUSTOR_CONTROLLER_ID: &str = "base:combustion_chamber_controller_t3";

/// 按登记 id 返回发电设备的单口规格；控制器返回单个发电口的规格。
pub fn spec_for(id: &str) -> Option<GenSpec> {
    match id {
        GENERATOR_T2_ID => Some(FUEL_GEN_T2),
        GAS_GENERATOR_T1_ID => Some(GAS_GEN_T1),
        COMBUSTOR_CONTROLLER_ID => Some(LARGE_COMBUSTOR_PORT),
        _ => None,
    }
}

/// 按登记 id 新建一台空载发电机；控制器按单个发电口建一台。
pub fn generator_for(id: &str) -> Option<Generator> {
    spec_for(id).map(Generator::new)
}

/// 大型燃烧室按给定发电口数建出相互独立的发电口，口数上限未设计，由调用方给定。
pub fn combustor_ports(ports: usize) -> Vec<Generator> {
    (0..ports)
        .map(|_| Generator::new(LARGE_COMBUSTOR_PORT))
        .collect()
}

/// 燃料登记 id 对应的燃烧类别（固体、液体、气体），不是燃料则返回 `None`。
pub fn burn_class(id: &str) -> Option<Burn> {
    heat_of(id).map(|f| f.burn)
}

/// 设备能否接受该燃料登记 id。
pub fn accepts_fuel(spec: &GenSpec, id: &str) -> bool {
    burn_class(id).is_some_and(|b| spec.accepts.contains(&b))
}

/// 一份燃料（固体 1 件，流体 100 毫升）按设备效率可换出的总能量，单位毫单位。
///
/// `portions` 为份数；先乘后除，不足 1 毫单位的部分舍去。
pub fn energy_mu_of(fuel: &Fuel, spec: &GenSpec, portions: u64) -> Mu {
    let per_portion = milli_heat(fuel, if fuel.burn == Burn::Solid { 1 } else { 100 });
    bounded(u128::from(per_portion) * u128::from(portions) * u128::from(spec.efficiency_pct) / 100)
}
