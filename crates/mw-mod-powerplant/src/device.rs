//! 设备运转的共同接口：设备只依赖游戏时间与口，不读墙钟，不碰网络与图形。

use crate::ports::Ports;
use crate::status::Stall;
use std::collections::BTreeMap;

/// 设备用到的物品与流体编号，按稳定键解析；宿主里没有的键当作没有。
#[derive(Clone, Default)]
pub struct Ids {
    items: BTreeMap<&'static str, u32>,
    fluids: BTreeMap<&'static str, u32>,
}

/// 设备认识的物品键（不带 `base:` 前缀）。
pub const ITEM_KEYS: &[&str] = &[
    "straw",
    "tar_residue",
    "plastic_scrap",
    "sludge_cake",
    "ash",
    "turbine_rotor_iron",
    "turbine_rotor_steel",
    "turbine_rotor_titanium",
    "turbine_rotor_refractory",
    "fission_rod_fresh",
    "fission_rod_spent",
    "fission_rod_cooled",
    "fission_rod_aged",
    "coke",
    "coal",
    "charcoal",
    "peat",
    "firewood",
];
/// 设备认识的流体键（不带 `base:` 前缀）。
pub const FLUID_KEYS: &[&str] = &[
    "waste_solvent",
    "steam",
    "water",
    "warm_water",
    "enriched_fuel_t1",
    "enriched_fuel_t2",
    "enriched_fuel_t3",
    "enriched_fuel_t4",
    "reactor_coolant",
    "reactor_booster",
    "inert_waste_liquid",
    "hot_plasma",
    "cooled_plasma",
    "fusion_feed_a",
    "fusion_feed_b",
];

impl Ids {
    /// 用宿主的名称表解析全部键。
    pub fn resolve(
        item: impl Fn(&str) -> Option<u32>,
        fluid: impl Fn(&str) -> Option<u32>,
    ) -> Self {
        Self {
            items: ITEM_KEYS
                .iter()
                .filter_map(|k| Some((*k, item(k)?)))
                .collect(),
            fluids: FLUID_KEYS
                .iter()
                .filter_map(|k| Some((*k, fluid(k)?)))
                .collect(),
        }
    }

    /// 物品键对应的编号。
    pub fn item(&self, key: &str) -> Option<u32> {
        self.items.get(key).copied()
    }

    /// 流体键对应的编号。
    pub fn fluid(&self, key: &str) -> Option<u32> {
        self.fluids.get(key).copied()
    }
}

/// 设备这一段时间的产出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    /// 放进电网发电缓冲的能量（毫单位）；缓冲放不下的部分设备不应烧。
    Fuel(u64),
    /// 常开的输出，单位/秒，直到下次推进；多个发电口按额定功率分摊。
    Free(u64),
    /// 不发电的设备（池式大堆芯），只说现在是不是在运转，外观换装用。
    None {
        /// 正在运转。
        running: bool,
    },
}

/// 大流量设备和口打交道的节拍（毫秒）：每拍算一次账，拍与拍之间口里的东西不动。
pub const BEAT_MS: u64 = 100;

/// 节拍器：把任意长短的推进换成整数拍，零头留到下一次，所以步长不影响拍数与拍点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Beat {
    /// 这一拍已经走了多少毫秒，小于 [`BEAT_MS`]。
    into: u64,
}

impl Beat {
    /// 过去 `dt_ms` 毫秒，返回走满了几拍。
    pub(crate) fn pass(&mut self, dt_ms: u64) -> u64 {
        let total = self.into.saturating_add(dt_ms);
        self.into = total % BEAT_MS;
        total / BEAT_MS
    }

    /// 离下一拍还有多少毫秒，1 至 [`BEAT_MS`]。
    pub(crate) fn wait_ms(self) -> u64 {
        BEAT_MS - self.into
    }

    /// 由存档里的 [`Beat::wait_ms`] 读回，超出范围为 `None`。
    pub(crate) fn from_wait(wait_ms: u64) -> Option<Self> {
        (1..=BEAT_MS).contains(&wait_ms).then(|| Self {
            into: BEAT_MS - wait_ms,
        })
    }
}

/// 一次推进的输入。
pub struct Run<'a> {
    /// 距上次推进过去的游戏毫秒。
    pub dt_ms: u64,
    /// 发电缓冲还能放进多少能量（毫单位）。
    pub room_mu: u64,
    /// 全部发电口合计的输出上限（单位/秒）。
    pub cap: u64,
    /// 电网在上次求解授予这座设备的功率（单位/秒），只有向电网取电的设备（聚变环）用。
    pub grid_units: u64,
    /// 设备的口。
    pub ports: &'a Ports,
    /// 物品与流体编号。
    pub ids: &'a Ids,
}

/// 一座成形设备的运转状态。
pub trait Device: Send + Sync {
    /// 推进 `run.dt_ms` 毫秒并返回产出。同一时刻再调一次（`dt_ms` 为 0）不得改变任何状态。
    fn run(&mut self, run: Run<'_>) -> Supply;

    /// 现在缺什么、堵在哪；什么都不缺为 `None`。正在出电的设备不会被问到。
    fn stall(&self, _ports: &Ports, _ids: &Ids) -> Option<Stall> {
        None
    }

    /// 设备自己需要电网在何时重新求解（例如到时降功率、燃料棒耗尽），没有则 `None`。
    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    /// 设备现在想从电网取多少功率（单位/秒），`cap` 是全部能量口的额定合计；不取电的设备为 0。
    fn demand(&self, _cap: u64) -> u64 {
        0
    }

    /// 聚变环的充能进度：缓冲能量（毫单位）与是否已启动运转；别的设备为 `None`。界面与测试读。
    fn charge(&self) -> Option<(u64, bool)> {
        None
    }

    /// 堆芯井第 `index` 格（行优先）现在是什么；只有裂变堆芯用，`fresh` 表示这格刚被重放过。
    fn set_cell(&mut self, _index: usize, _cell: mw_reactor::fission::Cell, _fresh: bool) {}

    /// 堆芯井某格燃料棒的剩余寿命（半毫秒），只有裂变堆芯有；界面与测试读。
    fn rod_life(&self, _row: usize, _col: usize) -> Option<u64> {
        None
    }

    /// 设定进汽阀（毫升/秒），超出上限的按上限；汽轮机与整机机组接受，池式大堆芯把它当作
    /// 蒸汽产量来设功率。返回是否接受。
    fn set_valve(&mut self, _ml_s: u64) -> bool {
        false
    }

    /// 堆芯现在每秒放出的热能烧出多少蒸汽（毫升）；不是池式大堆芯的为 0。画面读。
    fn steam_ml_s(&self) -> u64 {
        0
    }

    /// 刚刚有没有燃料棒进出；只有池式大堆芯有。画面读。
    fn refuelling(&self) -> bool {
        false
    }

    /// 进汽阀现在的有效值、默认值与上限（毫升/秒）；没装叶轮的汽轮机与别的设备为 `None`。窗口读。
    fn valve_range(&self) -> Option<(u64, u64, u64)> {
        None
    }

    /// 进汽阀的手动设定（毫升/秒），没设过为 `None`（用叶轮默认）；只有汽轮机有。
    fn valve(&self) -> Option<u64> {
        None
    }

    /// 设备在不在合格的反应堆厂房里；只有池式大堆芯关心，不合格时限功率。
    fn set_shelter(&mut self, _qualified: bool) {}

    /// 需要反应堆厂房的设备现在是否算在合格的厂房里；不需要厂房的为 `None`。
    fn shelter(&self) -> Option<bool> {
        None
    }

    /// 聚变环四个磁体格现在的方块名（不是磁体的格不列）；只有聚变环关心。
    fn set_magnets(&mut self, _magnets: &[&str]) {}

    /// 存档字节，格式随设备种类，由 [`crate::Kind::restore`] 读回。
    fn save(&self) -> Vec<u8>;
}
