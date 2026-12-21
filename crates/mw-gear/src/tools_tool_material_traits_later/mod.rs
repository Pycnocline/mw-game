//! 工具材料后期组：铁、镍钢、钛、钨四种材料的声明，五种特性的效果，剑与矛两种近战形状，
//! 训练木桩的伤害记录。
//!
//! 全部为整数运算；时间只用调用方传入的游戏毫秒，同样输入得到同样结果，与更新频率无关。
//! 登记册没给出的数值（剑与矛的基础伤害、价格、材料效率与耐久的具体数）不在这里写。

mod dummy;
mod effects;

pub use dummy::TrainingDummy;
pub use effects::{
    attack_with, efficiency_with, ore_drop, RegenClock, ToughCounter, KEEN_ATTACK_BONUS,
    LIGHT_EFFICIENCY_BONUS, REGEN_INTERVAL_MS, TOUGH_FREE_EVERY,
};

use crate::material::MaterialTable;
use crate::tool::Shape;

/// 五种特性。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trait {
    /// 坚韧：每 4 次耗耐久只扣 3 次。
    Tough,
    /// 轻巧：效率 +1。
    Light,
    /// 导热：矿石直接掉落熔炼产物。
    Conductive,
    /// 自愈：每 60 秒回 1 点。
    Regen,
    /// 锋利：攻击 +2。
    Keen,
}

impl Trait {
    /// 全部 5 种。
    pub const ALL: [Trait; 5] = [
        Trait::Tough,
        Trait::Light,
        Trait::Conductive,
        Trait::Regen,
        Trait::Keen,
    ];

    /// 标识 `base:trait_*` 里的键名。
    pub fn key(self) -> &'static str {
        match self {
            Trait::Tough => "tough",
            Trait::Light => "light",
            Trait::Conductive => "conductive",
            Trait::Regen => "regen",
            Trait::Keen => "keen",
        }
    }

    /// 特性标识。
    pub fn id(self) -> String {
        format!("base:trait_{}", self.key())
    }

    /// 材料表里的特性键名换成特性：材料表沿用 `sharp`、`self_heal`，对应锋利与自愈。
    pub fn from_material_key(key: &str) -> Option<Trait> {
        match key {
            "tough" => Some(Trait::Tough),
            "light" => Some(Trait::Light),
            "conductive" => Some(Trait::Conductive),
            "self_heal" | "regen" => Some(Trait::Regen),
            "sharp" | "keen" => Some(Trait::Keen),
            _ => None,
        }
    }
}

/// 某材料的特性；材料不在表里返回空表。
pub fn traits_of(table: &MaterialTable, material: &str) -> Vec<Trait> {
    table
        .get(material)
        .map(|m| {
            m.traits
                .iter()
                .filter_map(|k| Trait::from_material_key(k))
                .collect()
        })
        .unwrap_or_default()
}

/// 硬度等级：取档位与 4 的较小值。
pub fn capped_hardness(tier: u8) -> u8 {
    tier.min(4)
}

/// 一种材料的登记册声明；数值只写说明列给出的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialDecl {
    /// 登记册标识。
    pub id: &'static str,
    /// 材料表键名。
    pub key: &'static str,
    /// 工艺档位。
    pub tier: u8,
    /// 硬度等级。
    pub hardness: u8,
    /// 特性，空表示无特性。
    pub traits: &'static [Trait],
}

/// 本组四种材料。
pub const DECLS: [MaterialDecl; 4] = [
    MaterialDecl {
        id: "base:toolmat_iron",
        key: "iron",
        tier: 2,
        hardness: 2,
        traits: &[],
    },
    MaterialDecl {
        id: "base:toolmat_nickel_steel",
        key: "nickel_steel",
        tier: 3,
        hardness: 3,
        traits: &[Trait::Keen],
    },
    MaterialDecl {
        id: "base:toolmat_titanium",
        key: "titanium",
        tier: 4,
        hardness: 4,
        traits: &[Trait::Regen],
    },
    MaterialDecl {
        id: "base:toolmat_tungsten",
        key: "tungsten",
        tier: 5,
        hardness: 4,
        traits: &[Trait::Tough],
    },
];

/// 核对材料表与声明：档位、硬度、特性，以及“镍钢耐久高效率低”（相对钢）、“钨耐久最高”。
/// 返回不一致的说明，空表示一致。
pub fn check_table(table: &MaterialTable) -> Vec<String> {
    let mut bad = Vec::new();
    for d in &DECLS {
        let Some(m) = table.get(d.key) else {
            bad.push(format!("{}：材料表缺少 {}", d.id, d.key));
            continue;
        };
        if m.tier != d.tier || m.hardness != d.hardness || d.hardness != capped_hardness(d.tier) {
            bad.push(format!("{}：档位或硬度不一致", d.id));
        }
        if traits_of(table, d.key) != d.traits {
            bad.push(format!("{}：特性不一致", d.id));
        }
    }
    if let (Some(n), Some(s)) = (table.get("nickel_steel"), table.get("steel")) {
        if n.durability <= s.durability || n.efficiency >= s.efficiency {
            bad.push("base:toolmat_nickel_steel：应高耐久低效率".to_owned());
        }
    }
    if let Some(w) = table.get("tungsten") {
        let max = ["iron", "nickel_steel", "titanium", "steel", "bronze"]
            .iter()
            .filter_map(|k| table.get(k))
            .map(|m| m.durability)
            .max()
            .unwrap_or(0);
        if w.durability <= max {
            bad.push("base:toolmat_tungsten：耐久应最高".to_owned());
        }
    }
    bad
}

/// 近战武器形状：剑与矛，档位 t0 至 t5，用已有的 [`Shape`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    /// 剑：近战主武器。
    Sword,
    /// 矛：近战长距。
    Spear,
}

/// 矛的打击范围比剑多出的部分，超过半格（千分之五百格）。
pub const SPEAR_EXTRA_REACH_ABOVE_PERMILLE: u32 = 500;

impl Weapon {
    /// 物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Weapon::Sword => "base:tool_sword",
            Weapon::Spear => "base:tool_spear",
        }
    }

    /// 对应的工具形状。
    pub fn shape(self) -> Shape {
        match self {
            Weapon::Sword => Shape::Sword,
            Weapon::Spear => Shape::Spear,
        }
    }

    /// 打击范围比基础多出的千分之几格是否合格：矛要超过半格，剑不加。
    pub fn reach_ok(self, extra_permille: u32) -> bool {
        match self {
            Weapon::Sword => extra_permille == 0,
            Weapon::Spear => extra_permille > SPEAR_EXTRA_REACH_ABOVE_PERMILLE,
        }
    }
}
