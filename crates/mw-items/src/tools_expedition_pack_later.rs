//! 远行背囊规则：24 格物品加两个铜罐液体罐（每罐 8,000 毫升），背囊软管三种模式与罐位选择，
//! 液罐读数，以及喷灯从燃油罐取燃料。物品格走已有的 [`crate::Inventory`]，本模块只管液体。
//! 纯逻辑、整数运算，不依赖时钟。

/// 物品格数。
pub const PACK_SLOTS: usize = 24;
/// 液体罐个数。
pub const TANKS: usize = 2;
/// 每罐容量（毫升）。
pub const TANK_CAPACITY_ML: u32 = 8_000;
/// 软管一次操作的液量（毫升）。
pub const HOSE_STEP_ML: u32 = 1_000;
/// 内置手工台的边长（3×3）。
pub const CRAFT_GRID: usize = 3;

/// 铜罐允许装的液体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fluid {
    /// 水（软管可饮用的清水）。
    Water,
    /// 燃油（喷灯燃料）。
    Fuel,
    /// 冷却液。
    Coolant,
}

impl Fluid {
    /// 登记册里的液体标识。
    pub fn key(self) -> &'static str {
        match self {
            Fluid::Water => "base:water",
            Fluid::Fuel => "base:fuel_oil",
            Fluid::Coolant => "base:coolant",
        }
    }

    /// 由液体标识反查；铜罐不收的液体返回 `None`。
    pub fn from_key(key: &str) -> Option<Fluid> {
        [Fluid::Water, Fluid::Fuel, Fluid::Coolant]
            .into_iter()
            .find(|f| f.key() == key)
    }
}

/// 软管模式，滚轮按 吸取、倾倒、饮用 循环切换。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoseMode {
    /// 从方块或地面吸取液体入罐。
    Suck,
    /// 把罐里的液体向外倾倒。
    Pour,
    /// 饮用罐里的清水。
    Drink,
}

impl HoseMode {
    /// 下一种模式（滚轮向前）。
    pub fn next(self) -> HoseMode {
        match self {
            HoseMode::Suck => HoseMode::Pour,
            HoseMode::Pour => HoseMode::Drink,
            HoseMode::Drink => HoseMode::Suck,
        }
    }

    /// 上一种模式（滚轮向后）。
    pub fn prev(self) -> HoseMode {
        self.next().next()
    }
}

/// 一次软管操作的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoseOutcome {
    /// 成功，移动了这么多毫升（吸取为入罐量，倾倒为倒出量，饮用为饮下量）。
    Moved(u32),
    /// 对象不是远行背囊，软管不起效。
    NotExpeditionPack,
    /// 罐里的液体与要吸入的不同，或铜罐不收这种液体。
    FluidMismatch,
    /// 罐已满。
    TankFull,
    /// 罐是空的，或不足以完成操作。
    TankEmpty,
    /// 饮用只认清水。
    NotDrinkable,
}

/// 单个铜罐：空，或某种液体加毫升数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tank {
    content: Option<(Fluid, u32)>,
}

impl Tank {
    /// 罐内液体种类，空罐为 `None`。
    pub fn fluid(&self) -> Option<Fluid> {
        self.content.map(|(f, _)| f)
    }

    /// 罐内毫升数。
    pub fn amount(&self) -> u32 {
        self.content.map_or(0, |(_, a)| a)
    }

    /// 灌入至多 `ml`，返回实际灌入量；液体不同或已满返回 0。
    pub fn fill(&mut self, fluid: Fluid, ml: u32) -> u32 {
        if self.fluid().is_some_and(|f| f != fluid) {
            return 0;
        }
        let put = ml.min(TANK_CAPACITY_ML - self.amount());
        if put > 0 {
            self.content = Some((fluid, self.amount() + put));
        }
        put
    }

    /// 取出恰好 `ml`；不足时不动并返回 `None`。取空后罐回到空状态，可重新装别的液体。
    pub fn take(&mut self, ml: u32) -> Option<Fluid> {
        let (f, a) = self.content?;
        if a < ml {
            return None;
        }
        self.content = (a > ml).then_some((f, a - ml));
        Some(f)
    }
}

/// 液罐读数：显示在物品栏旁，给出两罐内容与软管当前模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gauge {
    /// 两罐的（液体，毫升）。
    pub tanks: [Option<(Fluid, u32)>; TANKS],
    /// 软管当前模式。
    pub mode: HoseMode,
    /// 软管选中的罐位。
    pub selected: usize,
}

/// 远行背囊的液体部分与软管状态；所选罐位记在软管上，随这个结构存档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpeditionPack {
    tanks: [Tank; TANKS],
    mode: HoseMode,
    selected: usize,
}

impl Default for ExpeditionPack {
    fn default() -> Self {
        Self {
            tanks: [Tank::default(); TANKS],
            mode: HoseMode::Suck,
            selected: 0,
        }
    }
}

impl ExpeditionPack {
    /// 空背囊，软管为吸取模式、选中 0 号罐。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读出某个罐；越界返回 `None`。
    pub fn tank(&self, i: usize) -> Option<&Tank> {
        self.tanks.get(i)
    }

    /// 软管当前模式。
    pub fn mode(&self) -> HoseMode {
        self.mode
    }

    /// 软管选中的罐位。
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// 滚轮切换模式：`forward` 为向前。
    pub fn scroll_mode(&mut self, forward: bool) {
        self.mode = if forward {
            self.mode.next()
        } else {
            self.mode.prev()
        };
    }

    /// 选择罐位；越界返回假。
    pub fn select_tank(&mut self, i: usize) -> bool {
        if i >= TANKS {
            return false;
        }
        self.selected = i;
        true
    }

    /// 液罐读数。
    pub fn gauge(&self) -> Gauge {
        Gauge {
            tanks: [self.tanks[0].content, self.tanks[1].content],
            mode: self.mode,
            selected: self.selected,
        }
    }

    /// 软管作用一次：吸取要给出 `source` 液体（来自方块或地面），倾倒与饮用忽略它。
    /// 每次恰好 [`HOSE_STEP_ML`]；吸取时源不足 1,000 的部分由调用方判断，这里只管罐。
    pub fn use_hose(&mut self, source: Option<Fluid>) -> HoseOutcome {
        let tank = &mut self.tanks[self.selected];
        match self.mode {
            HoseMode::Suck => {
                let Some(f) = source else {
                    return HoseOutcome::FluidMismatch;
                };
                if tank.fluid().is_some_and(|c| c != f) {
                    return HoseOutcome::FluidMismatch;
                }
                if tank.amount() + HOSE_STEP_ML > TANK_CAPACITY_ML {
                    return HoseOutcome::TankFull;
                }
                HoseOutcome::Moved(tank.fill(f, HOSE_STEP_ML))
            }
            HoseMode::Pour => match tank.take(HOSE_STEP_ML) {
                Some(_) => HoseOutcome::Moved(HOSE_STEP_ML),
                None => HoseOutcome::TankEmpty,
            },
            HoseMode::Drink => {
                if tank.fluid().is_some_and(|f| f != Fluid::Water) {
                    return HoseOutcome::NotDrinkable;
                }
                match tank.take(HOSE_STEP_ML) {
                    Some(_) => HoseOutcome::Moved(HOSE_STEP_ML),
                    None => HoseOutcome::TankEmpty,
                }
            }
        }
    }

    /// 喷灯取燃料：从第一个装燃油且够 `ml` 的罐取，返回取用的罐位；没有则不动并返回 `None`。
    pub fn draw_fuel(&mut self, ml: u32) -> Option<usize> {
        let i = self
            .tanks
            .iter()
            .position(|t| t.fluid() == Some(Fluid::Fuel) && t.amount() >= ml)?;
        self.tanks[i].take(ml).map(|_| i)
    }
}
