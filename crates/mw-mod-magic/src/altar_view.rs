//! 仪式祭台的只读视图，以及宿主据它取世界请求、从背包收供奉物的接口。

use crate::altar_field::GROWTH_OFFERING;
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};
use std::collections::BTreeMap;

/// 祭台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AltarView {
    /// 当前储量。
    pub cur: u32,
    /// 储量上限。
    pub cap: u32,
    /// 每秒回复。
    pub regen_per_s: u32,
    /// 供奉台上的供奉物。
    pub offerings: BTreeMap<String, u32>,
    /// 累计启动次数；效果系统据此认出新的一次。
    pub launched: u32,
    /// 最近一次启动的仪式标识。
    pub last: Option<String>,
    /// 认出的法阵半径，没有法阵是 0。
    pub circle: u32,
    /// 谐场回涌还要冷却多久（游戏毫秒）。
    pub echo_wait_ms: u64,
    /// 安宁还剩多久（游戏毫秒），0 表示没有生效。
    pub calm_left_ms: u64,
    /// 安宁生效时不刷敌怪的半径（格）。
    pub calm_radius: u32,
    /// 挂着的世界请求。
    pub requests: Vec<WorldRequest>,
}

impl WorldRequests for AltarView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

/// 供奉台上每种最多放几件。
const OFFER_CAP: u32 = 16;

impl Stocked for AltarView {
    /// 供奉物只进不出；仪式产生的是世界里的效果。
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        if item != GROWTH_OFFERING.0 {
            return 0;
        }
        let have = self.offerings.get(&format!("base:{item}")).copied();
        u64::from(OFFER_CAP.saturating_sub(have.unwrap_or(0)))
    }
}
