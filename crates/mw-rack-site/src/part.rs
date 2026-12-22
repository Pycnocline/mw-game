//! 能插进机柜的东西，以及它和物品名的对应。

use mw_rack::Tier;

const TIERS: [Tier; 3] = [Tier::One, Tier::Two, Tier::Three];

/// 定制机：物品名与目录标识。
const APPLIANCES: [(&str, &str); 9] = [
    ("rack_unit_index", "base:index_unit"),
    ("rack_unit_cache", "base:cache_unit"),
    ("rack_unit_process_1", "base:process_unit_1"),
    ("rack_unit_process_2", "base:process_unit_2"),
    ("rack_unit_process_4", "base:process_unit_4"),
    ("rack_unit_process_8", "base:process_unit_8"),
    ("rack_unit_load", "base:load_unit"),
    ("rack_unit_forecast", "base:forecast_unit"),
    ("rack_unit_camera", "base:camera_unit"),
];

/// 服务器软件：物品名与目录标识。
const SOFTWARE: [(&str, &str); 6] = [
    ("rack_soft_scheduler", "base:order_scheduler"),
    ("rack_soft_index", "base:indexer"),
    ("rack_soft_cache", "base:cache"),
    ("rack_soft_load", "base:load_scheduler"),
    ("rack_soft_forecast", "base:forecaster"),
    ("rack_soft_recorder", "base:recorder"),
];

/// 一件可插拔的东西。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// 定制机，带目录标识。
    Appliance(String),
    /// 空的服务器机箱，占一个插槽。
    Chassis,
    /// 处理器，装进服务器。
    Cpu(Tier),
    /// 内存，装进服务器。
    Memory(Tier),
    /// 软件，装进服务器，带目录标识。
    Software(String),
}

fn tier(suffix: &str) -> Option<Tier> {
    let n: usize = suffix.parse().ok()?;
    TIERS.get(n.checked_sub(1)?).copied()
}

impl Part {
    /// 物品名（可带 `base:`）对应的部件。不是机柜部件返回 `None`。
    pub fn from_item(name: &str) -> Option<Part> {
        let name = name.strip_prefix("base:").unwrap_or(name);
        if name == "rack_server" {
            return Some(Part::Chassis);
        }
        if let Some(t) = name.strip_prefix("rack_cpu_t") {
            return tier(t).map(Part::Cpu);
        }
        if let Some(t) = name.strip_prefix("rack_mem_t") {
            return tier(t).map(Part::Memory);
        }
        let find = |table: &[(&str, &str)]| table.iter().find(|x| x.0 == name).map(|x| x.1.into());
        find(&APPLIANCES)
            .map(Part::Appliance)
            .or_else(|| find(&SOFTWARE).map(Part::Software))
    }

    /// 拆下时还给玩家的物品名（不带 `base:`）。模组登记的设备没有自带物品名，返回 `None`。
    pub fn item_name(&self) -> Option<String> {
        let find = |table: &[(&str, &str)], id: &str| {
            table.iter().find(|x| x.1 == id).map(|x| x.0.to_string())
        };
        match self {
            Part::Appliance(id) => find(&APPLIANCES, id),
            Part::Software(id) => find(&SOFTWARE, id),
            Part::Chassis => Some("rack_server".into()),
            Part::Cpu(t) => Some(format!("rack_cpu_t{}", t.index() + 1)),
            Part::Memory(t) => Some(format!("rack_mem_t{}", t.index() + 1)),
        }
    }

    /// 全部自带部件的物品名，供物品表和内容检查使用。
    pub fn item_names() -> Vec<String> {
        let mut names = vec!["rack_server".to_string()];
        names.extend((1..=3).map(|t| format!("rack_cpu_t{t}")));
        names.extend((1..=3).map(|t| format!("rack_mem_t{t}")));
        names.extend(APPLIANCES.iter().chain(&SOFTWARE).map(|x| x.0.to_string()));
        names
    }
}
