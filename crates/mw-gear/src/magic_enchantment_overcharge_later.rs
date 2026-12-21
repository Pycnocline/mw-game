//! 工具与护甲模块（后续批）：伐木、勘测、踏阶、弹跳、稳行，以及谐能多用工具三级。
//!
//! 数值只取登记册说明列（均为“提议”）：伐木一次最多 32 块、每块多耗 1 点耐久；
//! 踏阶跨 1 格；弹跳跳跃高度 +50%；多用工具耐久 1,500、2 个模块位。
//! 全部整数，无随机，只看调用方给的输入，不依赖现实时间。

use crate::magic_life_essence_gear::{GearError, Modules};
use crate::Shape;

/// 伐木一次最多采伐的相连原木数。
pub const FELL_MAX_LOGS: u32 = 32;
/// 伐木每采伐一块多耗的耐久。
pub const FELL_EXTRA_WEAR: u32 = 1;
/// 勘测每次读数耗能：不耗能。
pub const SURVEY_ENERGY: u64 = 0;
/// 踏阶自动跨上的最大台阶高度（格）。
pub const STEP_MAX_RISE: u32 = 1;
/// 弹跳的跳跃高度加成（百分数）。
pub const SPRING_BONUS_PCT: u32 = 50;
/// 多用工具三级的最大耐久。
pub const MULTI_DURABILITY: u32 = 1_500;
/// 多用工具三级的模块位数。
pub const MULTI_MODULE_SLOTS: usize = 2;
/// 多用工具可切换的四种形态，按镐、斧、铲、锄排列。
pub const MULTI_FORMS: [&str; 4] = ["pickaxe", "axe", "shovel", "hoe"];

/// 一次伐木的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FellPlan {
    /// 实际采伐的原木数，不超过 [`FELL_MAX_LOGS`]。
    pub felled: u32,
    /// 因伐木额外消耗的耐久（每块 [`FELL_EXTRA_WEAR`]）。
    pub extra_wear: u32,
}

/// 按相连原木总数计划一次伐木：只伐前 32 块，每块多耗 1 点耐久。
pub fn fell_plan(connected_logs: u32) -> FellPlan {
    let felled = connected_logs.min(FELL_MAX_LOGS);
    FellPlan {
        felled,
        extra_wear: felled * FELL_EXTRA_WEAR,
    }
}

/// 伐木只能装在斧上，其他工具形状返回 `false`。
pub fn fell_fits(shape: Shape) -> bool {
    shape == Shape::Axe
}

/// 勘测读数：所视方块的谐谱与所在区的谐场值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurveyReading {
    /// 所视方块的谐谱，成分键与数量，按键排序，不含零量。
    pub spectrum: Vec<(String, u32)>,
    /// 所在区谐场当前值。
    pub zone_cur: u64,
    /// 所在区谐场上限。
    pub zone_cap: u64,
}

/// 生成头盔勘测读数；谐谱按成分键排序并去掉零量，读数不耗能。
pub fn survey_reading(spectrum: &[(&str, u32)], zone_cur: u64, zone_cap: u64) -> SurveyReading {
    let mut s: Vec<(String, u32)> = spectrum
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| ((*k).to_owned(), *n))
        .collect();
    s.sort();
    SurveyReading {
        spectrum: s,
        zone_cur,
        zone_cap,
    }
}

/// 踏阶：台阶高度（格）不超过 1 时自动跨上，更高则不会。
pub fn step_up(rise: u32) -> bool {
    rise <= STEP_MAX_RISE
}

/// 弹跳：跳跃高度（毫格）加 50%，向下取整。
pub fn spring_jump_mm(base_mm: u32) -> u32 {
    base_mm + base_mm * SPRING_BONUS_PCT / 100
}

/// 靴子模块位上两个模块是否可同装：弹跳可与缓冲同装，其余靴子模块也互不排斥，
/// 同一模块不能装两次。
pub fn boots_compatible(a: &str, b: &str) -> bool {
    a != b
}

/// 脚下地形。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    /// 普通地面。
    Normal,
    /// 冰面：打滑。
    Ice,
    /// 泥沼：减速。
    Mire,
}

/// 稳行：冰面打滑与泥沼减速的影响。返回移动速度千分比（1000 为不变）与是否打滑；
/// 没装稳行时冰面打滑、泥沼速度按 `mire_permille`（调用方给的泥沼速度千分比）。
pub fn tread_effect(terrain: Terrain, has_tread: bool, mire_permille: u32) -> (u32, bool) {
    if has_tread {
        return (1_000, false);
    }
    match terrain {
        Terrain::Normal => (1_000, false),
        Terrain::Ice => (1_000, true),
        Terrain::Mire => (mire_permille, false),
    }
}

/// 谐能多用工具三级：一件工具四种形态共用耐久与模块位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiTool {
    form: usize,
    wear: u32,
    modules: Modules,
}

impl Default for MultiTool {
    fn default() -> Self {
        Self::new()
    }
}

impl MultiTool {
    /// 新工具：镐形态、无磨损、无模块。
    pub fn new() -> Self {
        Self {
            form: 0,
            wear: 0,
            modules: Modules::new(),
        }
    }

    /// 当前形态键名。
    pub fn form(&self) -> &'static str {
        MULTI_FORMS[self.form]
    }

    /// 切换形态；键名不在四种之内返回 `false`。切换不耗耐久。
    pub fn switch(&mut self, form: &str) -> bool {
        match MULTI_FORMS.iter().position(|f| *f == form) {
            Some(i) => {
                self.form = i;
                true
            }
            None => false,
        }
    }

    /// 剩余耐久。
    pub fn remaining(&self) -> u32 {
        MULTI_DURABILITY - self.wear
    }

    /// 消耗耐久；不足时不扣并返回 `false`，恰好耗尽返回 `true`。
    pub fn use_once(&mut self, amount: u32) -> bool {
        if self.wear + amount > MULTI_DURABILITY {
            return false;
        }
        self.wear += amount;
        true
    }

    /// 装入模块，至多 2 个。
    pub fn install(&mut self, module: &str) -> Result<(), GearError> {
        self.modules.install(module)
    }

    /// 已装模块。
    pub fn modules(&self) -> &[String] {
        self.modules.installed()
    }

    /// 以当前形态伐木：只有斧形态可用，按计划多耗耐久。
    /// 形态不对或耐久不足返回 `None`，什么都不扣。
    pub fn fell(&mut self, connected_logs: u32) -> Option<FellPlan> {
        if self.form() != "axe" {
            return None;
        }
        let plan = fell_plan(connected_logs);
        self.use_once(plan.extra_wear).then_some(plan)
    }
}
