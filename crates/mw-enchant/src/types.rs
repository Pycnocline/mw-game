//! 铭刻附魔的基础类型、常量与目标掩码。

pub use crate::error::EnchantError;

/// 物品附加数据键，写入 `mw-items::ItemData`。
pub const ENCH_DATA_KEY: &str = "ench.v1";
/// 当前 `ench.v1` 二进制格式版本号。
pub const ENCH_VERSION: u8 = 1;
/// 单件装备允许的常规词条硬上限。
pub const MAX_REGULAR_ENTRIES: usize = 4;
/// 单件装备允许的禁忌刻痕硬上限。
pub const MAX_CURSE_ENTRIES: usize = 1;
/// 单件装备允许拓印出卷轴的最大次数。
pub const MAX_IMPRINTS: u8 = 2;
/// 工具与武器的基础词条容量。
pub const BASE_CAP_TOOL: u8 = 4;
/// 护甲单件的基础词条容量。
pub const BASE_CAP_ARMOR: u8 = 3;
/// 连锁采掘叠加共鸣与禁忌加值后的全局硬上限。
pub const MAX_VEIN_CHAIN: u16 = 16;

/// 六大共鸣谱系。枚举顺序即余数分配与并列决胜的固定顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lineage {
    /// 典籍：通用、效率、精准、护甲基础。
    Archive,
    /// 晶矿：采掘连锁、额外析出、远程贯穿、磁吸。
    Crystal,
    /// 炉火：自动熔炼、余烬刃锋、踏熔行石。
    Hearth,
    /// 自然：踏水凝冰、疾风羽落、荆棘、采掘修补。
    Sylvan,
    /// 信号：范围施工、回声打击、动能突进、反震护盾。
    Signal,
    /// 深渊：破锋穿甲、潮汐气囊、灵魂绑定、禁忌刻痕。
    Abyssal,
}

impl Lineage {
    /// 固定枚举顺序的全体谱系表。
    pub const ALL: [Lineage; 6] = [
        Lineage::Archive,
        Lineage::Crystal,
        Lineage::Hearth,
        Lineage::Sylvan,
        Lineage::Signal,
        Lineage::Abyssal,
    ];

    /// 在 `[u32; 6]` 权重或能量数组中的固定下标。
    pub const fn index(self) -> usize {
        match self {
            Lineage::Archive => 0,
            Lineage::Crystal => 1,
            Lineage::Hearth => 2,
            Lineage::Sylvan => 3,
            Lineage::Signal => 4,
            Lineage::Abyssal => 5,
        }
    }

    /// 稳定的英文小写标识。
    pub const fn id(self) -> &'static str {
        match self {
            Lineage::Archive => "archive",
            Lineage::Crystal => "crystal",
            Lineage::Hearth => "hearth",
            Lineage::Sylvan => "sylvan",
            Lineage::Signal => "signal",
            Lineage::Abyssal => "abyssal",
        }
    }

    /// 中文显示名。
    pub const fn label(self) -> &'static str {
        match self {
            Lineage::Archive => "典籍",
            Lineage::Crystal => "晶矿",
            Lineage::Hearth => "炉火",
            Lineage::Sylvan => "自然",
            Lineage::Signal => "信号",
            Lineage::Abyssal => "深渊",
        }
    }
}

/// 装备或卷轴的铭刻目标类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetKind {
    /// 采掘/施工工具（镐、斧、铲、剪刀）。
    Tool,
    /// 武器（待底座 `WeaponSpec` 落地后接线）。
    Weapon,
    /// 头盔。
    ArmorHead,
    /// 胸甲。
    ArmorChest,
    /// 护腿。
    ArmorLegs,
    /// 靴子。
    ArmorBoots,
    /// 铭文卷轴（可容纳任意词条）。
    Scroll,
}

impl TargetKind {
    /// 是否属于四件护甲之一。
    pub const fn is_armor(self) -> bool {
        matches!(
            self,
            Self::ArmorHead | Self::ArmorChest | Self::ArmorLegs | Self::ArmorBoots
        )
    }

    /// 该目标的基础词条容量（不含 `curse_unstable` 加成）。
    pub const fn base_capacity(self) -> u8 {
        if self.is_armor() {
            BASE_CAP_ARMOR
        } else {
            BASE_CAP_TOOL
        }
    }
}

/// 词条适用的目标位掩码。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetMask(pub u8);

impl TargetMask {
    /// 工具位。
    pub const TOOL: Self = Self(1 << 0);
    /// 武器位。
    pub const WEAPON: Self = Self(1 << 1);
    /// 头盔位。
    pub const HEAD: Self = Self(1 << 2);
    /// 胸甲位。
    pub const CHEST: Self = Self(1 << 3);
    /// 护腿位。
    pub const LEGS: Self = Self(1 << 4);
    /// 靴子位。
    pub const BOOTS: Self = Self(1 << 5);
    /// 全部四件护甲。
    pub const ALL_ARMOR: Self = Self(Self::HEAD.0 | Self::CHEST.0 | Self::LEGS.0 | Self::BOOTS.0);
    /// 全部装备类别。
    pub const ALL: Self = Self(Self::TOOL.0 | Self::WEAPON.0 | Self::ALL_ARMOR.0);

    /// 按位并集。
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// 判定目标类别是否被此掩码允许。卷轴可容纳任意词条。
    pub const fn allows(self, target: TargetKind) -> bool {
        let bit = match target {
            TargetKind::Tool => Self::TOOL.0,
            TargetKind::Weapon => Self::WEAPON.0,
            TargetKind::ArmorHead => Self::HEAD.0,
            TargetKind::ArmorChest => Self::CHEST.0,
            TargetKind::ArmorLegs => Self::LEGS.0,
            TargetKind::ArmorBoots => Self::BOOTS.0,
            TargetKind::Scroll => return true,
        };
        (self.0 & bit) != 0
    }
}

/// 词条互斥组。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MutexGroup {
    /// 掉落转换：`auto_smelt` / `silk_shape` / `fortune_ore` 三选一。
    DropMode,
    /// 采掘范围：`vein_chain` / `area_work` 二选一。
    MineShape,
    /// 禁忌上限：每件装备最多 1 条禁忌刻痕。
    CurseLimit,
}

/// 单条铭刻词条记录，使用稳定字符串词条 ID。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EnchantEntry {
    /// 词条稳定标识（如 `quick_hand`）。
    pub id: String,
    /// 词条等级（从 1 起）。
    pub level: u8,
}

impl EnchantEntry {
    /// 构造一条词条记录。
    pub fn new(id: impl Into<String>, level: u8) -> Self {
        Self {
            id: id.into(),
            level,
        }
    }
}

/// 随物品保存的完整铭刻数据，对应 `ench.v1`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnchantData {
    /// 编码格式版本（当前为 [`ENCH_VERSION`]）。
    pub version: u8,
    /// 已消耗的拓印次数（`0..=2`）。
    pub imprints_used: u8,
    /// 按 `id` 严格升序排列的词条列表。
    pub entries: Vec<EnchantEntry>,
    /// 更高版本编码时原样保留的尾随字节（当前版本 1 恒为空）。
    pub trailing: Vec<u8>,
}

impl Default for EnchantData {
    fn default() -> Self {
        Self {
            version: ENCH_VERSION,
            imprints_used: 0,
            entries: Vec::new(),
            trailing: Vec::new(),
        }
    }
}

impl EnchantData {
    /// 按 `id` 查询词条等级。
    pub fn level_of(&self, id: &str) -> Option<u8> {
        self.entries.iter().find(|e| e.id == id).map(|e| e.level)
    }

    /// 是否包含指定词条。
    pub fn contains(&self, id: &str) -> bool {
        self.entries.iter().any(|e| e.id == id)
    }

    /// 将词条列表按 `id` 升序规范化。
    pub fn sort_entries(&mut self) {
        self.entries.sort_by(|a, b| a.id.cmp(&b.id));
    }

    /// 是否无词条、无高版本尾字节且拓印次数为 0。
    pub fn is_empty(&self) -> bool {
        self.version == ENCH_VERSION
            && self.imprints_used == 0
            && self.entries.is_empty()
            && self.trailing.is_empty()
    }
}
