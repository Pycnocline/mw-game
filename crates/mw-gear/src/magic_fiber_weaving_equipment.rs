//! 纺织装备与矿晶：缝纫台制衣、工装模块位、谐质富集台与矿晶粉碎、染色缸。
//!
//! 整数运算，不含任何时钟；物品用字符串键。数值来自登记册说明列，
//! 标“提议”的数值在分片里标 `provisional`，说明列没给的返回 `None`。

/// 缝纫台做 1 件工装外套用的布匹数。
pub const JACKET_CLOTH: u32 = 8;
/// 一级工装手套与工装帽用的布匹数（提议）。
pub const SMALL_GARMENT_CLOTH: u32 = 4;
/// 每件工装的改装模块位数。
pub const MODULE_SLOTS: usize = 2;
/// 富集台一簇矿晶用的矿石数。
pub const ORE_PER_CLUSTER: u32 = 1;
/// 富集台一簇矿晶用的刚（谐）数。
pub const RIGID_PER_CLUSTER: u32 = 4;
/// 粉碎一簇矿晶得到的矿粉份数。
pub const POWDER_PER_CLUSTER: u32 = 3;
/// 染色缸每次染色耗用的谐质，不耗谐质（提议）。
pub const DYE_ESSENCE: u32 = 0;

/// 缝纫台能做的三种工装。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Garment {
    /// 工装外套。
    Jacket,
    /// 工装手套。
    Gloves,
    /// 工装帽。
    Hood,
}

impl Garment {
    /// 登记 id 里的名字前缀，例如外套为 `work_jacket`。
    pub fn key(self) -> &'static str {
        match self {
            Garment::Jacket => "work_jacket",
            Garment::Gloves => "work_gloves",
            Garment::Hood => "work_hood",
        }
    }
}

/// 一件工装需要的布匹数。外套按缝纫台说明为 8；手套与帽只给了一级的 4（提议），
/// 二级、三级的配比说明列没有数值，返回 `None`。档位只有 1 至 3。
pub fn cloth_needed(garment: Garment, tier: u8) -> Option<u32> {
    match (garment, tier) {
        (_, 0) | (_, 4..) => None,
        (Garment::Jacket, _) => Some(JACKET_CLOTH),
        (_, 1) => Some(SMALL_GARMENT_CLOTH),
        _ => None,
    }
}

/// 缝纫失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SewError {
    /// 这个档位没有配方（说明列没给用料）。
    NoRecipe,
    /// 布匹不足，不扣料。
    ShortCloth {
        /// 需要的布匹。
        need: u32,
        /// 现有的布匹。
        have: u32,
    },
}

/// 模块位放入失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotError {
    /// 两个位都满了。
    Full,
    /// 同一个模块已经装过。
    Duplicate,
}

/// 一件做好的工装与它的改装模块位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gear {
    /// 工装种类。
    pub garment: Garment,
    /// 档位，1 至 3。
    pub tier: u8,
    modules: Vec<String>,
}

impl Gear {
    /// 已装的模块，按装入顺序。
    pub fn modules(&self) -> &[String] {
        &self.modules
    }

    /// 装入一个改装模块。
    pub fn install(&mut self, module: &str) -> Result<(), SlotError> {
        if self.modules.iter().any(|m| m == module) {
            return Err(SlotError::Duplicate);
        }
        if self.modules.len() >= MODULE_SLOTS {
            return Err(SlotError::Full);
        }
        self.modules.push(module.to_string());
        Ok(())
    }

    /// 卸下一个模块，返回是否确有此模块。
    pub fn remove(&mut self, module: &str) -> bool {
        let before = self.modules.len();
        self.modules.retain(|m| m != module);
        self.modules.len() != before
    }
}

/// 在缝纫台上缝一件：布匹够才扣料并产出，不够不扣。
pub fn sew(garment: Garment, tier: u8, cloth: &mut u32) -> Result<Gear, SewError> {
    let need = cloth_needed(garment, tier).ok_or(SewError::NoRecipe)?;
    if *cloth < need {
        return Err(SewError::ShortCloth { need, have: *cloth });
    }
    *cloth -= need;
    Ok(Gear {
        garment,
        tier,
        modules: Vec::new(),
    })
}

/// 富集失败时各项缺口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnrichShort {
    /// 缺的矿石。
    pub ore: u32,
    /// 缺的刚。
    pub rigid: u32,
}

/// 谐质富集台：每簇用 1 块矿石与 4 刚，批量做 `n` 簇，库存不够就整批不做、不扣料。
/// 返回做出的簇数。
pub fn enrich(ore: &mut u32, rigid: &mut u32, n: u32) -> Result<u32, EnrichShort> {
    let (need_ore, need_rigid) = (ORE_PER_CLUSTER * n, RIGID_PER_CLUSTER * n);
    let short = EnrichShort {
        ore: need_ore.saturating_sub(*ore),
        rigid: need_rigid.saturating_sub(*rigid),
    };
    if short.ore > 0 || short.rigid > 0 {
        return Err(short);
    }
    *ore -= need_ore;
    *rigid -= need_rigid;
    Ok(n)
}

/// 粉碎 `clusters` 簇矿晶得到的矿粉份数。
pub fn crush(clusters: u32) -> u32 {
    clusters * POWDER_PER_CLUSTER
}

/// 矿晶 id 对应的矿石键，例如 `base:ore_cluster_iron` 得 `iron`；不是矿晶返回 `None`。
pub fn cluster_ore(id: &str) -> Option<&str> {
    id.strip_prefix("base:ore_cluster_")
        .filter(|k| !k.is_empty())
}

/// 染色缸的谐质耗用：始终为 0，只耗染料与水（提议）。
pub fn dye_essence_cost() -> u32 {
    DYE_ESSENCE
}
