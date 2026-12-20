//! 封印区内容组（world-gated-realm）：试炼台、供奉台与各区特产的编号对应，
//! 输入口窗口判定、进度面板文字、入口信标的已解封计数，以及供奉兑换比例。
//! 试炼累计与解封沿用 `realm` 模块的 `Trial` 与 `TrialState`。
use crate::{Trial, TrialProgress, TrialState};

/// 封印区数量。
pub const ZONE_COUNT: u8 = 6;

/// 从形如 `base:trial_altar_3` 的标识末尾取封印区编号，只接受 1 至 6。
pub fn zone_from_id(id: &str) -> Option<u8> {
    let n: u8 = id.rsplit('_').next()?.parse().ok()?;
    (1..=ZONE_COUNT).contains(&n).then_some(n)
}

/// 试炼台标识对应的试炼配置（窗口与规定数量），其他标识返回 `None`。
pub fn trial_for_altar(id: &str) -> Option<Trial> {
    let zone = id
        .strip_prefix("base:trial_altar_")
        .and_then(zone_from_id)?;
    Trial::for_zone(zone)
}

/// 输入口窗口 (t − window, t]：交付时刻 `at_ms` 在 `now_ms` 的窗口内（右闭、左开）。
pub fn in_window(now_ms: u64, at_ms: u64, window_ms: u64) -> bool {
    at_ms <= now_ms && now_ms - at_ms < window_ms
}

/// 试炼进度面板的文字：未解封时给出累计数与还差多少，解封后显示已解封。
pub fn panel_text(p: &TrialProgress, need: u32) -> String {
    if p.unlocked {
        "已解封".to_owned()
    } else {
        format!("窗口内 {}/{need}，还差 {}", p.in_window, p.remaining)
    }
}

/// 供奉兑换：交付规定数量 `need` 换一份特产精炼品，不足一份的零头不兑换。
/// `need` 为 0 时返回 0。
pub fn exchange_refined(delivered: u64, need: u32) -> u64 {
    delivered.checked_div(u64::from(need)).unwrap_or(0)
}

/// 入口信标列出的已解封区编号（升序）；`states` 按 1 至 6 区顺序给出。
pub fn unlocked_zones(states: &[TrialState]) -> Vec<u8> {
    (1..=ZONE_COUNT)
        .zip(states)
        .filter(|(_, s)| s.unlocked_at().is_some())
        .map(|(zone, _)| zone)
        .collect()
}

/// 一个封印区各方块与物品的标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneIds {
    /// 封印区矿方块。
    pub ore: &'static str,
    /// 封印区原矿块物品。
    pub ore_chunk: &'static str,
    /// 试炼台方块。
    pub trial_altar: &'static str,
    /// 供奉台方块。
    pub offering_altar: &'static str,
    /// 特产精炼品物品。
    pub refined: &'static str,
    /// 封印区材料物品。
    pub material: &'static str,
}

const IDS: [ZoneIds; 6] = [
    zone_ids(1),
    zone_ids(2),
    zone_ids(3),
    zone_ids(4),
    zone_ids(5),
    zone_ids(6),
];

macro_rules! ids {
    ($($n:literal),*) => {
        const fn zone_ids(zone: u8) -> ZoneIds {
            match zone {
                $($n => ZoneIds {
                    ore: concat!("base:ore_realm_", $n),
                    ore_chunk: concat!("base:item_ore_chunk_realm_", $n),
                    trial_altar: concat!("base:trial_altar_", $n),
                    offering_altar: concat!("base:offering_altar_", $n),
                    refined: concat!("base:item_specialty_refined_", $n),
                    material: concat!("base:mat_realm_", $n),
                },)*
                _ => panic!("封印区编号只能是 1 至 6"),
            }
        }
    };
}
ids!(1, 2, 3, 4, 5, 6);

/// 取某封印区的各标识，编号不在 1 至 6 时返回 `None`。
pub fn zone_ids_of(zone: u8) -> Option<ZoneIds> {
    IDS.get(usize::from(zone.checked_sub(1)?)).copied()
}
