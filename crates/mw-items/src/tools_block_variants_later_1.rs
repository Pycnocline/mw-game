//! 方块外观变体规则：雕刻刀滚轮切换外观、右键改变已放置方块的外观。
//! 外观按“族”分组（石头 8、木板 6、玄武岩 6、玻璃 4、原木 4、混凝土 6、砖 5），
//! 外观只是方块的一个属性值，不改变方块的底，也不耗材料与耐久。
//! 纯逻辑、整数运算，与游戏时间无关。

/// 外观族：一类基础建材可选的外观集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LookFamily {
    /// 石头外观，8 种。
    Stone,
    /// 木板外观，6 种。
    Planks,
    /// 玄武岩外观，6 种。
    Basalt,
    /// 玻璃外观，4 种。
    Glass,
    /// 原木外观，4 种。
    Log,
    /// 混凝土外观，6 种。
    Concrete,
    /// 砖外观，5 种。
    Brick,
}

impl LookFamily {
    /// 本组涉及的全部外观族。
    pub const ALL: [LookFamily; 7] = [
        LookFamily::Stone,
        LookFamily::Planks,
        LookFamily::Basalt,
        LookFamily::Glass,
        LookFamily::Log,
        LookFamily::Concrete,
        LookFamily::Brick,
    ];

    /// 族名，用于拼出外观标识 `base:look_<族名>_<后缀>`。
    pub fn name(self) -> &'static str {
        match self {
            LookFamily::Stone => "stone",
            LookFamily::Planks => "planks",
            LookFamily::Basalt => "basalt",
            LookFamily::Glass => "glass",
            LookFamily::Log => "log",
            LookFamily::Concrete => "concrete",
            LookFamily::Brick => "brick",
        }
    }

    /// 本族外观后缀，顺序即滚轮切换顺序。
    pub fn suffixes(self) -> &'static [&'static str] {
        match self {
            LookFamily::Stone => &[
                "brick", "cobble", "smooth", "tile", "chiseled", "mossy", "cracked", "pillar",
            ],
            LookFamily::Planks => &[
                "board",
                "parquet",
                "herringbone",
                "crate",
                "lattice",
                "weathered",
            ],
            LookFamily::Basalt => &["polished", "brick", "tile", "column", "rough", "ribbed"],
            LookFamily::Glass => &["framed", "tinted", "pane", "frosted"],
            LookFamily::Log => &["bark", "stripped", "ringed", "beam"],
            LookFamily::Concrete => &["smooth", "panel", "grooved", "hazard", "riveted", "tiled"],
            LookFamily::Brick => &["red", "plain", "herringbone", "glazed", "arched"],
        }
    }

    /// 本族外观种数。
    pub fn count(self) -> usize {
        self.suffixes().len()
    }

    /// 第 `index` 种外观的完整标识，越界为 `None`。
    pub fn look_key(self, index: usize) -> Option<String> {
        let s = self.suffixes().get(index)?;
        Some(format!("base:look_{}_{s}", self.name()))
    }

    /// 由外观标识反查 (族, 序号)。
    pub fn parse_look(key: &str) -> Option<(LookFamily, usize)> {
        let rest = key.strip_prefix("base:look_")?;
        Self::ALL.into_iter().find_map(|f| {
            let suf = rest.strip_prefix(f.name())?.strip_prefix('_')?;
            let i = f.suffixes().iter().position(|s| *s == suf)?;
            Some((f, i))
        })
    }
}

/// 可被外观系统改造的基础建材（外观的“底”）。
pub const BASE_BLOCKS: [&str; 3] = ["base:concrete", "base:brick", "base:ceramic_tile"];

/// 一个已放置方块的外观属性：所属族与族内序号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockLook {
    /// 外观族。
    pub family: LookFamily,
    /// 族内序号，恒小于 `family.count()`。
    pub index: usize,
}

impl BlockLook {
    /// 某族的默认（第 0 种）外观。
    pub fn default_of(family: LookFamily) -> Self {
        Self { family, index: 0 }
    }

    /// 外观的完整标识。
    pub fn key(self) -> String {
        self.family.look_key(self.index).unwrap_or_default()
    }
}

/// 雕刻刀：记住当前选中的外观序号，不耗材料与耐久。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisel {
    selected: usize,
    uses: u64,
}

impl Chisel {
    /// 新刀，选中第 0 种外观。
    pub fn new() -> Self {
        Self {
            selected: 0,
            uses: 0,
        }
    }

    /// 当前选中序号（相对瞄准方块所属的族解释）。
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// 已成功改变外观的次数，仅作统计，不限制使用。
    pub fn uses(&self) -> u64 {
        self.uses
    }

    /// 滚轮切换：`delta` 为正向后、为负向前，在 `family` 的外观间循环；返回新序号。
    pub fn scroll(&mut self, family: LookFamily, delta: i32) -> usize {
        let n = family.count() as i64;
        let cur = (self.selected as i64).min(n - 1);
        self.selected = (cur + delta as i64).rem_euclid(n) as usize;
        self.selected
    }

    /// 右键已放置方块：把外观改为当前选中的一种（序号超出该族时取末尾）。
    /// 返回外观是否真的发生了变化。不消耗材料与耐久。
    pub fn apply(&mut self, block: &mut BlockLook) -> bool {
        let target = self.selected.min(block.family.count() - 1);
        if target == block.index {
            return false;
        }
        block.index = target;
        self.uses += 1;
        true
    }
}

impl Default for Chisel {
    fn default() -> Self {
        Self::new()
    }
}
