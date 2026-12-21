//! 封印区后期内容组（world-gated-realm-later）：解封进度碑的刻面、纪念台与奖杯、
//! 秘境进度图条目、试炼纪录面板的历史最高值，以及入口激活件。
//! 试炼累计与解封沿用 `realm` 与 `world_gated_realm`。
use crate::world_gated_realm::{zone_ids_of, ZONE_COUNT};
use crate::{Trial, TrialState};

/// 进度碑的一枚刻面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facet {
    /// 封印区编号 1 至 6。
    pub zone: u8,
    /// 是否已点亮（该区已解封）。
    pub lit: bool,
}

/// 进度碑六枚刻面，按区编号排列；`states` 少于六项时缺的区视为未解封。
pub fn stele_facets(states: &[TrialState]) -> [Facet; 6] {
    core::array::from_fn(|i| Facet {
        zone: i as u8 + 1,
        lit: states.get(i).is_some_and(|s| s.unlocked_at().is_some()),
    })
}

/// 解封纪念台标识（`base:realm_trophy_N`），编号只接受 1 至 6。
pub fn memorial_id(zone: u8) -> Option<String> {
    zone_ids_of(zone).map(|_| format!("base:realm_trophy_{zone}"))
}

/// 纪念台刻字：解封时刻（游戏毫秒）与达成的 300 秒累计量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memorial {
    /// 解封时刻，游戏毫秒。
    pub unlocked_ms: u64,
    /// 达成时窗口内的累计量。
    pub reached: u32,
}

/// 某区解封当刻出现的纪念台；尚未解封返回 `None`。`reached` 由调用方在解封时记下。
pub fn memorial(state: &TrialState, reached: u32) -> Option<Memorial> {
    state.unlocked_at().map(|unlocked_ms| Memorial {
        unlocked_ms,
        reached,
    })
}

/// 首个封印区解封奖杯：任一区已解封。
pub fn first_unseal_trophy(states: &[TrialState]) -> bool {
    states.iter().any(|s| s.unlocked_at().is_some())
}

/// 六区全部解封奖杯：给出六区的达成时刻（按区编号）；任一未解封返回 `None`。
pub fn all_unsealed_trophy(states: &[TrialState]) -> Option<[u64; 6]> {
    if states.len() < usize::from(ZONE_COUNT) {
        return None;
    }
    let mut out = [0u64; 6];
    for (slot, s) in out.iter_mut().zip(states) {
        *slot = s.unlocked_at()?;
    }
    Some(out)
}

/// 秘境进度图里一个区的条目：解封状态与试炼要求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapEntry {
    /// 封印区编号。
    pub zone: u8,
    /// 是否已解封。
    pub unlocked: bool,
    /// 试炼窗口，毫秒。
    pub window_ms: u64,
    /// 窗口内规定数量。
    pub need: u32,
}

/// 秘境进度图的六个条目。
pub fn realm_map(states: &[TrialState]) -> Vec<MapEntry> {
    (1..=ZONE_COUNT)
        .filter_map(|zone| {
            let t = Trial::for_zone(zone)?;
            let unlocked = states
                .get(usize::from(zone) - 1)
                .is_some_and(|s| s.unlocked_at().is_some());
            Some(MapEntry {
                zone,
                unlocked,
                window_ms: t.window_ms,
                need: t.need,
            })
        })
        .collect()
}

/// 试炼纪录面板：只记录历史最高的窗口累计量，不会降低。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordPanel {
    best: u32,
}

impl RecordPanel {
    /// 用一次窗口累计量更新纪录，返回是否刷新。
    pub fn observe(&mut self, in_window: u32) -> bool {
        let better = in_window > self.best;
        if better {
            self.best = in_window;
        }
        better
    }

    /// 历史最高累计量。
    pub const fn best(&self) -> u32 {
        self.best
    }
}

/// 入口激活件：一次性材料，消耗后入口永久开启。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entrance {
    open: bool,
}

impl Entrance {
    /// 放入激活件：入口未开时消耗一件并开启，返回 `true`；已开启时不消耗，返回 `false`。
    pub fn activate(&mut self) -> bool {
        !std::mem::replace(&mut self.open, true)
    }

    /// 入口是否已永久开启。
    pub const fn is_open(&self) -> bool {
        self.open
    }
}

/// 激活件所需的材料能级（说明列：能级 3 配方）。
pub const ACTIVATOR_ENERGY_LEVEL: u8 = 3;
