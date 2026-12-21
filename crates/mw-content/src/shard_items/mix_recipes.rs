//! 混合机与离心机的暂定机器配方（待平衡、待设计）。
//!
//! 分片 `industry-chemistry-later` 只说混合机按声明比例整批混合、不损耗，`industry-ore-later`
//! 只说离心机把混合物按声明比例原量拆回，两者的比例、工时与功率都是 `null`。这里落三种粉料混合：
//! 每种的投入份数之和等于混合粉的产出份数，离心机按同一比例拆回，投入与产出逐份守恒。
//! 粉加液的浆料、溶液需要“物品加流体进、物品出”的机器配方，现有流体配方只出流体，暂不接。
//! 混合粉是自有命名的新物品，由 [`mix_item_rows`] 追加；编号带 `shardm_mix_` / `shardm_unmix_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 混合机工位名：同系列各档共用一份配方，取最低一档的物品键。
pub const MIXER_STATION: &str = "mixer_t2";
/// 离心机工位名，同上。
pub const CENTRIFUGE_STATION: &str = "centrifuge_t2";

/// 一种声明比例的粉料混合：混合粉物品键、显示名、两种组分（物品键与份数）。
pub struct Blend {
    /// 混合粉的物品键。
    pub key: &'static str,
    /// 混合粉的显示名。
    pub name: &'static str,
    /// 两种组分，物品键与一批的份数；混合粉的产出份数是两者之和。
    pub parts: [(&'static str, u32); 2],
}

/// 暂定的三种混合（待平衡）。
pub const BLENDS: &[Blend] = &[
    Blend {
        key: "mix_glass_batch",
        name: "玻璃配料",
        parts: [("powder_quartz", 3), ("powder_clay", 1)],
    },
    Blend {
        key: "mix_silicon_charge",
        name: "硅还原混料",
        parts: [("powder_quartz", 1), ("powder_carbon", 1)],
    },
    Blend {
        key: "mix_sulfur_coal",
        name: "硫煤混粉",
        parts: [("powder_sulfur", 1), ("powder_coal", 1)],
    },
];

/// 混合机一批的工时，毫秒。
pub const MIX_MS: u64 = 3000;
/// 离心机一批的工时，毫秒。
pub const UNMIX_MS: u64 = 4000;

impl Blend {
    /// 一批混合粉的份数，等于两种组分份数之和。
    pub fn total(&self) -> u32 {
        self.parts.iter().map(|p| p.1).sum()
    }

    fn tail(&self) -> &'static str {
        self.key.trim_start_matches("mix_")
    }

    fn usable(&self, exists: &impl Fn(&str) -> bool) -> bool {
        self.parts.iter().all(|p| exists(p.0))
    }
}

/// 追加到物品表的混合粉物品行。
pub fn mix_item_rows() -> Vec<Value> {
    BLENDS
        .iter()
        .map(|b| {
            json!({"key": b.key, "name": b.name, "category": "material",
                   "max_stack": super::DEFAULT_STACK, "color": 0xA0_96_82})
        })
        .collect()
}

fn unmix_id(b: &Blend) -> String {
    format!("{PROVISIONAL_PREFIX}unmix_{}", b.tail())
}

/// 混合机与离心机的配方。`exists` 判断物品键是否已登记，缺料的混合跳过。
pub fn mix_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let (Some(mx), Some(ce)) = (
        station_balance(MIXER_STATION),
        station_balance(CENTRIFUGE_STATION),
    ) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for b in BLENDS.iter().filter(|b| b.usable(exists)) {
        let inputs: Vec<Value> = b
            .parts
            .iter()
            .map(|(k, n)| json!({"item": k, "count": n}))
            .collect();
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}mix_{}", b.tail()),
            "station": MIXER_STATION,
            "output": {"item": b.key, "count": b.total()},
            "inputs": inputs, "time_ms": MIX_MS, "energy": energy_for(mx, MIX_MS)}),
        );
        // 离心机：一整批混合粉拆回两种组分；第二组分作为副产出并入，见 [`mix_byproducts`]。
        out.push(json!({"id": unmix_id(b), "station": CENTRIFUGE_STATION,
            "output": {"item": b.parts[0].0, "count": b.parts[0].1},
            "inputs": [{"item": b.key, "count": b.total()}],
            "time_ms": UNMIX_MS, "energy": energy_for(ce, UNMIX_MS)}));
    }
    out
}

/// 离心机配方的第二产出：`(配方编号, 物品键, 数量)`。与 [`mix_recipes`] 同源。
pub fn mix_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    BLENDS
        .iter()
        .filter(|b| b.usable(exists))
        .map(|b| (unmix_id(b), b.parts[1].0.to_owned(), b.parts[1].1))
        .collect()
}
