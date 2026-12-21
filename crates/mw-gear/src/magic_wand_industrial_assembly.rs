//! 谐导棒组：三级容量、端帽组装、棒身、棒头位与三种棒头、充谐速度。
//! 数值只取登记册说明列；棒头的数值是提议。纯整数，时间由宿主传入。

/// 四种基谐的键名，顺序为刚、流、炽、蚀，对应 [`Wand`] 的存量下标。
pub const BASES: [&str; 4] = ["rigid", "flow", "heat", "decay"];
/// 刚的下标。
pub const RIGID: usize = 0;
/// 流的下标。
pub const FLOW: usize = 1;
/// 充谐台从谐罐补谐的速度，每秒 10。
pub const CHARGE_PER_S: u32 = 10;

/// 一级谐导棒的声明：标识、端帽标识、档位、每种基谐的容量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WandDecl {
    /// 谐导棒标识。
    pub id: &'static str,
    /// 端帽标识。
    pub cap_id: &'static str,
    /// 档位。
    pub tier: u8,
    /// 四种基谐各自的容量。
    pub capacity: u32,
}

/// 三级谐导棒，按档位升序。
pub const WANDS: [WandDecl; 3] = [
    WandDecl {
        id: "base:wand_t1",
        cap_id: "base:wand_cap_t1",
        tier: 1,
        capacity: 50,
    },
    WandDecl {
        id: "base:wand_t2",
        cap_id: "base:wand_cap_t2",
        tier: 2,
        capacity: 150,
    },
    WandDecl {
        id: "base:wand_t3",
        cap_id: "base:wand_cap_t3",
        tier: 3,
        capacity: 400,
    },
];

/// 五种棒身，只影响外观与耐久。
pub const SHAFTS: [&str; 5] = [
    "base:wand_shaft_iron",
    "base:wand_shaft_copper",
    "base:wand_shaft_bronze",
    "base:wand_shaft_steel",
    "base:wand_shaft_gold",
];

/// 本组的研究项：解锁棒头位与三种棒头。
pub const RESEARCH: &str = "base:research_wand_focus";

/// 按档位查声明。
pub fn decl(tier: u8) -> Option<&'static WandDecl> {
    WANDS.iter().find(|w| w.tier == tier)
}

/// 端帽组装：板与同级控制板的档位必须相同，返回端帽档位（决定容量）。
pub fn assemble_cap(plate_tier: u8, board_tier: u8) -> Result<u8, GearError> {
    if plate_tier != board_tier || decl(plate_tier).is_none() {
        return Err(GearError::TierMismatch);
    }
    Ok(plate_tier)
}

/// 充谐台在给定时间内从谐罐补入的量，向下取整；宿主应按整段时间调用。
pub fn charged_in(dt_ms: u64) -> u32 {
    (dt_ms.saturating_mul(u64::from(CHARGE_PER_S)) / 1000).min(u64::from(u32::MAX)) as u32
}

/// 补入 `amount` 单位所需毫秒，向上取整。
pub fn time_to_charge_ms(amount: u32) -> u64 {
    (u64::from(amount) * 1000).div_ceil(u64::from(CHARGE_PER_S))
}

/// 本组规则的错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearError {
    /// 板与控制板档位不一致或不是一至三级。
    TierMismatch,
    /// 棒身标识不在五种之内。
    UnknownShaft,
    /// 棒头位已被占用。
    SlotTaken,
    /// 没有装棒头。
    NoFocus,
    /// 基谐存量不足，附缺口。
    Short(u32),
}

/// 三种棒头（提议）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// 修补：对手持工具点击，耗刚 2 修复 10 点耐久。
    Mend,
    /// 催长：点击作物，耗流 4 推进一个生长阶段。
    Grow,
    /// 搬运：点击容器，耗流 1 把 4 格内同种掉落物吸入。
    Gather,
}
impl Focus {
    /// 棒头物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Mend => "base:wand_focus_mend",
            Self::Grow => "base:wand_focus_grow",
            Self::Gather => "base:wand_focus_gather",
        }
    }
    /// 单次动作的消耗：基谐下标与数量。
    pub fn cost(self) -> (usize, u32) {
        match self {
            Self::Mend => (RIGID, 2),
            Self::Grow => (FLOW, 4),
            Self::Gather => (FLOW, 1),
        }
    }
}

/// 一次棒头动作的效果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// 修复耐久点数。
    Repair(u32),
    /// 推进的生长阶段数。
    Growth(u32),
    /// 吸附半径（格）。
    Gather(u32),
}

/// 一根谐导棒：档位、四种基谐存量、棒身、一个棒头位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wand {
    tier: u8,
    stock: [u32; 4],
    shaft: &'static str,
    focus: Option<Focus>,
}
impl Wand {
    /// 用端帽档位与棒身组装一根空棒。
    pub fn assemble(cap_tier: u8, shaft: &str) -> Result<Self, GearError> {
        decl(cap_tier).ok_or(GearError::TierMismatch)?;
        let shaft = SHAFTS
            .iter()
            .find(|s| **s == shaft)
            .ok_or(GearError::UnknownShaft)?;
        Ok(Self {
            tier: cap_tier,
            stock: [0; 4],
            shaft,
            focus: None,
        })
    }
    /// 每种基谐的容量。
    pub fn capacity(&self) -> u32 {
        decl(self.tier).map_or(0, |d| d.capacity)
    }
    /// 某基谐的存量。
    pub fn amount(&self, base: usize) -> u32 {
        self.stock[base]
    }
    /// 棒身标识。
    pub fn shaft(&self) -> &'static str {
        self.shaft
    }
    /// 补入某基谐，不超过容量，返回实际补入量。
    pub fn fill(&mut self, base: usize, amount: u32) -> u32 {
        let room = self.capacity() - self.stock[base];
        let moved = amount.min(room);
        self.stock[base] += moved;
        moved
    }
    /// 装棒头；棒头位只有一个，已装则拒绝。
    pub fn equip(&mut self, f: Focus) -> Result<(), GearError> {
        if self.focus.is_some() {
            return Err(GearError::SlotTaken);
        }
        self.focus = Some(f);
        Ok(())
    }
    /// 取下棒头。
    pub fn unequip(&mut self) -> Option<Focus> {
        self.focus.take()
    }
    /// 使用棒头：从该棒存量里扣基谐，不足不扣。
    pub fn use_focus(&mut self) -> Result<Effect, GearError> {
        let f = self.focus.ok_or(GearError::NoFocus)?;
        let (base, n) = f.cost();
        if self.stock[base] < n {
            return Err(GearError::Short(n - self.stock[base]));
        }
        self.stock[base] -= n;
        Ok(match f {
            Focus::Mend => Effect::Repair(10),
            Focus::Grow => Effect::Growth(1),
            Focus::Gather => Effect::Gather(4),
        })
    }
}
