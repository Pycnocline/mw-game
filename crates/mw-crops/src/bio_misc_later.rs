//! 农业后期零散规则：温室林木槽与果木槽、肉畜淘汰、流体折算、手工炊具与后期菌种。
//!
//! 纯规则、整数运算，同样输入得到同样结果。数量与耗时只写登记册给出的部分。

/// 一个树槽最多种几株。
pub const TREE_SLOT_PLANTS: u8 = 16;
/// 成年肉畜淘汰所得（物品、件数）。
pub const SWINE_CULL: [(&str, u32); 3] = [
    ("base:meat_raw", 3),
    ("base:hide", 1),
    ("base:bone_meal", 1),
];
/// 蛋白液作培养底料时，用量是生物质的百分之几。
pub const PROTEIN_BIOMASS_PCT: u32 = 50;

/// 树槽种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeSlotKind {
    /// 林木槽：产原木与树苗。
    Timber,
    /// 果木槽：只种果木，产野果与树苗。
    Orchard,
}

/// 树槽产物种类；数量待设计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeYield {
    /// 原木。
    Log,
    /// 野果。
    Fruit,
    /// 树苗。
    Sapling,
}

/// 种树被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantError {
    /// 槽里已是另一种树。
    Mixed,
    /// 超过 16 株。
    Full,
    /// 果木槽只收果木。
    NotFruit,
}

/// 一个树槽。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeSlot {
    kind: TreeSlotKind,
    species: Option<String>,
    plants: u8,
}

impl TreeSlot {
    /// 空槽。
    pub fn new(kind: TreeSlotKind) -> Self {
        Self {
            kind,
            species: None,
            plants: 0,
        }
    }

    /// 当前株数。
    pub fn plants(&self) -> u8 {
        self.plants
    }

    /// 当前树种。
    pub fn species(&self) -> Option<&str> {
        self.species.as_deref()
    }

    /// 种下 `count` 株 `species`；`is_fruit` 由调用方按树种给出。失败时槽不变。
    pub fn plant(&mut self, species: &str, is_fruit: bool, count: u8) -> Result<(), PlantError> {
        if self.kind == TreeSlotKind::Orchard && !is_fruit {
            return Err(PlantError::NotFruit);
        }
        if self.species.as_deref().is_some_and(|s| s != species) {
            return Err(PlantError::Mixed);
        }
        let total = self
            .plants
            .checked_add(count)
            .filter(|n| *n <= TREE_SLOT_PLANTS)
            .ok_or(PlantError::Full)?;
        if total > 0 {
            self.species = Some(species.to_owned());
        }
        self.plants = total;
        Ok(())
    }

    /// 收获得到的产物种类；树苗保留在槽里，空槽没有产物。
    pub fn harvest(&self) -> &'static [TreeYield] {
        match (self.plants, self.kind) {
            (0, _) => &[],
            (_, TreeSlotKind::Timber) => &[TreeYield::Log, TreeYield::Sapling],
            (_, TreeSlotKind::Orchard) => &[TreeYield::Fruit, TreeYield::Sapling],
        }
    }
}

/// 淘汰一头肉畜的所得；未成年没有。
pub fn swine_cull(adult: bool) -> &'static [(&'static str, u32)] {
    if adult {
        &SWINE_CULL
    } else {
        &[]
    }
}

/// 需要 `biomass` 份生物质的培养配方改用蛋白液时的用量，不足一份进一。
pub fn protein_for_biomass(biomass: u32) -> u32 {
    biomass.saturating_mul(PROTEIN_BIOMASS_PCT).div_ceil(100)
}

/// 液肥折成的肥料份数，1 比 1。
pub fn fertilizer_from_fluid(units: u32) -> u32 {
    units
}

/// 搅乳桶的一步：鲜奶出奶油，奶油出黄油，其他原料不收。
pub fn churn(input: &str) -> Option<&'static str> {
    match input {
        "base:milk" => Some("base:cream"),
        "base:cream" => Some("base:butter"),
        _ => None,
    }
}

/// 冰盒使用 `uses` 次后剩下的冰屑；冰屑不够返回 `None`。
pub fn icebox_use(ice_shards: u32, uses: u32) -> Option<u32> {
    ice_shards.checked_sub(uses)
}

/// 后期菌种的转化产物：主产物与副产物。原料不对返回 `None`。
pub fn strain_output(strain: &str, input: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match (strain, input) {
        ("base:strain_cellulose", "base:sawdust" | "base:wood_pulp") => {
            ("base:biomass", Some("base:fluid_ethanol"))
        }
        ("base:strain_fixer", "base:biomass") => ("base:fluid_fertilizer", None),
        ("base:strain_acetic", "base:fluid_ethanol") => ("base:vinegar", None),
        ("base:strain_lactic", "base:milk") => ("base:cheese", None),
        _ => return None,
    })
}
