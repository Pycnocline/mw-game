//! 发生器的只读视图，以及它对宿主各接口的回答。

use crate::generator_kind::{GeneratorKind, DECAY_CAP, GENERATOR_FUEL_CAP};
use mw_magic::Essence;
use mw_runtime::sites::craft_link::FedByChest;
use mw_runtime::sites::power_link::Generates;
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};

/// 温差桩一次可交出的秒数：只为让电源不见底，电网实际用多少由功率决定。
const THERMAL_SECONDS: u64 = 3600;
/// 电网能量的毫单位。
pub(crate) const MILLI: u64 = 1000;

/// 发生器的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorView {
    /// 种类。
    pub kind: GeneratorKind,
    /// 没点燃的燃料与件数；衰谐堆是 `("", 谐)`。
    pub fuel: Option<(String, u32)>,
    /// 已点燃还没用掉的能量（毫单位）。
    pub reserve_mu: u64,
    /// 现在的最大功率。
    pub output: u64,
    pub(crate) turn: u32,
    pub(crate) requests: Vec<WorldRequest>,
}

impl Generates for GeneratorView {
    fn offer_mu(&self) -> u64 {
        if self.kind == GeneratorKind::Thermal {
            return self.output * MILLI * THERMAL_SECONDS;
        }
        let items = self.fuel.as_ref().map_or(0, |f| u64::from(f.1));
        self.reserve_mu + items * self.kind.energy_per_item() * MILLI
    }

    fn max_output(&self) -> u64 {
        self.output
    }

    fn crowd(&self) -> Option<&'static str> {
        Some(self.kind.key())
    }
}

impl FedByChest for GeneratorView {
    fn wanted(&self) -> Vec<(&'static str, u32)> {
        // 只在快烧完时取料，免得把箱子一下搬空。
        let held = self.fuel.as_ref().map_or(0, |f| f.1);
        if held >= 4 {
            return Vec::new();
        }
        self.kind
            .fuels()
            .iter()
            .filter(|f| self.fuel.as_ref().is_none_or(|(i, _)| i == *f))
            .map(|&f| (f, 8 - held))
            .collect()
    }
}

impl Needs for GeneratorView {
    fn need(&self) -> Option<(String, u32)> {
        if self.kind != GeneratorKind::Decay {
            return None;
        }
        let held = self.fuel.as_ref().map_or(0, |f| f.1);
        let kind = Essence::ALL[self.turn as usize % Essence::ALL.len()];
        (held < DECAY_CAP).then(|| (kind.key().to_owned(), DECAY_CAP - held))
    }
}

impl Stocked for GeneratorView {
    /// 发生器不出货。
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        if !self.kind.fuels().contains(&item) {
            return 0;
        }
        match &self.fuel {
            Some((held, n)) if held == item => u64::from(GENERATOR_FUEL_CAP.saturating_sub(*n)),
            Some(_) => 0,
            None => u64::from(GENERATOR_FUEL_CAP),
        }
    }
}

impl WorldRequests for GeneratorView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}
