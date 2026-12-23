//! 生质祭坛核心的只读视图。

use crate::life_core::LIFE_RECIPES;
use crate::life_reactor::LIFE_KIND;
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};
use std::collections::BTreeMap;

/// 台上最多放几件原料。
const INPUT_CAP: u32 = 16;

/// 核心的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreView {
    /// 档位。
    pub tier: u8,
    /// 储量毫升。
    pub ml: u32,
    /// 储量上限。
    pub cap_ml: u32,
    /// 灌注速度（毫升每秒）。
    pub speed: u32,
    /// 台上的原料与件数。
    pub input: Option<(String, u32)>,
    /// 正在灌的产物与已灌、所需毫升。
    pub job: Option<(&'static str, u32, u32)>,
    pub(crate) out: BTreeMap<String, u32>,
    pub(crate) requests: Vec<WorldRequest>,
}

impl Needs for CoreView {
    fn need(&self) -> Option<(String, u32)> {
        let room = self.cap_ml.saturating_sub(self.ml);
        (room > 0).then(|| (LIFE_KIND.to_owned(), room))
    }
}

impl WorldRequests for CoreView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Stocked for CoreView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.out
            .iter()
            .map(|(i, n)| (i.clone(), u64::from(*n)))
            .collect()
    }

    fn accepts(&self, item: &str) -> u64 {
        if !LIFE_RECIPES.iter().any(|r| r.1 == item) {
            return 0;
        }
        match &self.input {
            Some((held, n)) if held == item => u64::from(INPUT_CAP - n),
            Some(_) => 0,
            None => u64::from(INPUT_CAP),
        }
    }
}
