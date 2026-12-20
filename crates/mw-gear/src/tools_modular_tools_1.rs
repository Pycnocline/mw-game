//! 第一批工具材料声明：木、燧石、骨、青铜、钢。
//! 声明只写登记册说明列给出的数值；没给的项为 `None`，由材料表或后续任务补。
//! [`check_table`] 核对材料表与声明在已给数值上一致。纯整数。

use crate::material::MaterialTable;

/// 握柄资格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleRule {
    /// 可做握柄，耐久系数（百分比）。
    Coef(u32),
    /// 不可做握柄。
    Forbidden,
    /// 登记册没有给出。
    Unspecified,
}

/// 一种材料的登记册声明。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialDecl {
    /// 登记册标识。
    pub id: &'static str,
    /// 材料表键名。
    pub key: &'static str,
    /// 工艺档位。
    pub tier: u8,
    /// 硬度等级。
    pub hardness: u8,
    /// 效率（每秒破坏量），未给为 `None`。
    pub efficiency: Option<u32>,
    /// 基础耐久，未给为 `None`。
    pub durability: Option<u32>,
    /// 握柄规则。
    pub handle: HandleRule,
    /// 箍件固定耐久加值，未给为 `None`。
    pub binding: Option<u32>,
    /// 特性键名，空表示无特性。
    pub traits: &'static [&'static str],
    /// 是否手工成形（不走浇铸）。
    pub hand_formed: bool,
}

/// 本组五种材料，按档位升序。
pub const DECLS: [MaterialDecl; 5] = [
    MaterialDecl {
        id: "base:toolmat_wood",
        key: "wood",
        tier: 0,
        hardness: 0,
        efficiency: Some(2),
        durability: Some(60),
        handle: HandleRule::Coef(100),
        binding: None,
        traits: &[],
        hand_formed: false,
    },
    MaterialDecl {
        id: "base:toolmat_flint",
        key: "flint",
        tier: 1,
        hardness: 1,
        efficiency: Some(4),
        durability: Some(120),
        handle: HandleRule::Forbidden,
        binding: None,
        traits: &["sharp"],
        hand_formed: false,
    },
    MaterialDecl {
        id: "base:toolmat_bone",
        key: "bone",
        tier: 1,
        hardness: 1,
        efficiency: None,
        durability: None,
        handle: HandleRule::Unspecified,
        binding: None,
        traits: &["light"],
        hand_formed: true,
    },
    MaterialDecl {
        id: "base:toolmat_bronze",
        key: "bronze",
        tier: 2,
        hardness: 2,
        efficiency: Some(6),
        durability: Some(400),
        handle: HandleRule::Coef(120),
        binding: Some(50),
        traits: &["conductive"],
        hand_formed: false,
    },
    MaterialDecl {
        id: "base:toolmat_steel",
        key: "steel",
        tier: 3,
        hardness: 3,
        efficiency: Some(7),
        durability: Some(800),
        handle: HandleRule::Coef(150),
        binding: Some(100),
        traits: &["tough"],
        hand_formed: false,
    },
];

/// 按登记册标识查声明。
pub fn decl(id: &str) -> Option<&'static MaterialDecl> {
    DECLS.iter().find(|d| d.id == id)
}

/// 该材料能否做握柄：`Some(系数)` 可做，`None` 不可做或登记册未给。
pub fn handle_coef(d: &MaterialDecl) -> Option<u32> {
    match d.handle {
        HandleRule::Coef(c) => Some(c),
        _ => None,
    }
}

/// 核对材料表与声明：逐项列出在已给数值上不一致的说明，空表示一致。
pub fn check_table(table: &MaterialTable) -> Vec<String> {
    let mut bad = Vec::new();
    for d in &DECLS {
        let Some(m) = table.get(d.key) else {
            bad.push(format!("{}：材料表缺少 {}", d.id, d.key));
            continue;
        };
        let mut cmp = |name: &str, same: bool| {
            if !same {
                bad.push(format!("{}：{name} 与材料表不一致", d.id));
            }
        };
        cmp("档位", m.tier == d.tier);
        cmp("硬度", m.hardness == d.hardness);
        cmp("效率", d.efficiency.is_none_or(|v| v == m.efficiency));
        cmp("耐久", d.durability.is_none_or(|v| v == m.durability));
        cmp("箍件", d.binding.is_none_or(|v| v == m.binding));
        let handle_ok = match d.handle {
            HandleRule::Coef(c) => m.handle == Some(c),
            HandleRule::Forbidden => m.handle.is_none(),
            HandleRule::Unspecified => true,
        };
        cmp("握柄", handle_ok);
        cmp("特性", m.traits.iter().eq(d.traits.iter()));
    }
    bad
}
