//! 模块化护甲后期组：4 部位 × 4 甲片材料、三种衬里、四种扣件、整件组装与损坏修复、
//! 四种改装件的效果、整套加成。
//!
//! 全部为整数运算，时间只用调用方传入的游戏毫秒，同样输入得到同样结果。
//! 登记册没给出的数值（改装件重复安装、水下停留延长量、扣件特性内容等）不在这里编造。

mod piece;

pub use piece::{fall_damage, set_bonus_active, wear_with_set_bonus, ArmorPiece, Fireproof};

/// 每件护甲的改装槽数。
pub const MOD_SLOTS: usize = 2;
/// 防火改装件的冷却（毫秒）：5 秒。
pub const FIREPROOF_COOLDOWN_MS: u64 = 5_000;
/// 整套加成：耐久磨损降低的百分比。
pub const SET_BONUS_WEAR_REDUCTION_PERCENT: u32 = 20;
/// 助跳改装件能直接迈上的方块高度（格）。
pub const STEP_UP_BLOCKS: u32 = 1;

/// 护甲部位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArmorSlot {
    /// 头盔。
    Head,
    /// 胸甲。
    Chest,
    /// 护腿。
    Legs,
    /// 靴子。
    Feet,
}

impl ArmorSlot {
    /// 全部 4 个部位。
    pub const ALL: [ArmorSlot; 4] = [
        ArmorSlot::Head,
        ArmorSlot::Chest,
        ArmorSlot::Legs,
        ArmorSlot::Feet,
    ];

    /// 标识里的键名：`head`、`chest`、`legs`、`feet`。
    pub fn key(self) -> &'static str {
        match self {
            ArmorSlot::Head => "head",
            ArmorSlot::Chest => "chest",
            ArmorSlot::Legs => "legs",
            ArmorSlot::Feet => "feet",
        }
    }

    /// 组装一件护甲需要的甲片份数：头 2、胸 4、腿 3、脚 2。
    pub fn plate_count(self) -> u32 {
        match self {
            ArmorSlot::Head => 2,
            ArmorSlot::Chest => 4,
            ArmorSlot::Legs => 3,
            ArmorSlot::Feet => 2,
        }
    }

    /// 整件护甲标识 `base:armor_{部位}`。
    pub fn armor_id(self) -> String {
        format!("base:armor_{}", self.key())
    }
}

/// 甲片材料（4 种）。档位为按材料表同名材料推出的暂定值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlateMaterial {
    /// 皮。
    Leather,
    /// 青铜。
    Bronze,
    /// 钢。
    Steel,
    /// 钛。
    Titanium,
}

impl PlateMaterial {
    /// 全部 4 种材料，档位升序。
    pub const ALL: [PlateMaterial; 4] = [
        PlateMaterial::Leather,
        PlateMaterial::Bronze,
        PlateMaterial::Steel,
        PlateMaterial::Titanium,
    ];

    /// 标识里的键名。
    pub fn key(self) -> &'static str {
        match self {
            PlateMaterial::Leather => "leather",
            PlateMaterial::Bronze => "bronze",
            PlateMaterial::Steel => "steel",
            PlateMaterial::Titanium => "titanium",
        }
    }

    /// 暂定档位：皮 0、青铜 2、钢 3、钛 4。
    pub fn tier(self) -> u8 {
        match self {
            PlateMaterial::Leather => 0,
            PlateMaterial::Bronze => 2,
            PlateMaterial::Steel => 3,
            PlateMaterial::Titanium => 4,
        }
    }

    /// 甲片标识 `base:plate_{部位}_{材料}`。
    pub fn plate_id(self, slot: ArmorSlot) -> String {
        format!("base:plate_{}_{}", slot.key(), self.key())
    }
}

/// 衬里，决定耐久。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lining {
    /// 皮衬里。
    Leather,
    /// 布衬里。
    Cloth,
    /// 钢丝网衬里。
    WireMesh,
}

impl Lining {
    /// 全部 3 种衬里。
    pub const ALL: [Lining; 3] = [Lining::Leather, Lining::Cloth, Lining::WireMesh];

    /// 标识里的键名：`leather`、`cloth`、`wire_mesh`。
    pub fn key(self) -> &'static str {
        match self {
            Lining::Leather => "leather",
            Lining::Cloth => "cloth",
            Lining::WireMesh => "wire_mesh",
        }
    }

    /// 衬里决定的耐久：皮 100、布 150、钢丝网 300。
    pub fn durability(self) -> u32 {
        match self {
            Lining::Leather => 100,
            Lining::Cloth => 150,
            Lining::WireMesh => 300,
        }
    }
}

/// 扣件材料；每件扣件带一个特性，特性内容登记册未给。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fastener {
    /// 素扣件。
    Plain,
    /// 青铜扣件。
    Bronze,
    /// 钢扣件。
    Steel,
    /// 钛扣件。
    Titanium,
}

impl Fastener {
    /// 全部 4 种扣件。
    pub const ALL: [Fastener; 4] = [
        Fastener::Plain,
        Fastener::Bronze,
        Fastener::Steel,
        Fastener::Titanium,
    ];

    /// 标识里的键名。
    pub fn key(self) -> &'static str {
        match self {
            Fastener::Plain => "plain",
            Fastener::Bronze => "bronze",
            Fastener::Steel => "steel",
            Fastener::Titanium => "titanium",
        }
    }
}

/// 四种改装件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorMod {
    /// 助跳：仅脚部。
    Step,
    /// 防火：免疫熔岩接触伤害，5 秒冷却。
    Fireproof,
    /// 缓降：坠落伤害减半。
    Featherfall,
    /// 水下呼吸：仅头盔。
    Breath,
}

impl ArmorMod {
    /// 标识 `base:armor_mod_*`。
    pub fn id(self) -> &'static str {
        match self {
            ArmorMod::Step => "base:armor_mod_step",
            ArmorMod::Fireproof => "base:armor_mod_fireproof",
            ArmorMod::Featherfall => "base:armor_mod_featherfall",
            ArmorMod::Breath => "base:armor_mod_breath",
        }
    }

    /// 该改装件限定的部位；`None` 表示登记册没有限定。
    pub fn only_slot(self) -> Option<ArmorSlot> {
        match self {
            ArmorMod::Step => Some(ArmorSlot::Feet),
            ArmorMod::Breath => Some(ArmorSlot::Head),
            _ => None,
        }
    }
}

/// 组装与改装失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorError {
    /// 甲片份数不足。
    NotEnoughPlates {
        /// 需要的份数。
        need: u32,
        /// 实际给出的份数。
        have: u32,
    },
    /// 两个改装槽都满了。
    ModSlotsFull,
    /// 该改装件不能装在这个部位。
    WrongSlot,
}
