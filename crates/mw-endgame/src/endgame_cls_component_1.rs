//! 终局组件一组：催化前体、星核燃料、星际微粒、三种合金与耐星陶瓷的规则（#598）。
//!
//! 全部整数运算。包含三部分：合金形态的微份含量与守恒核对、星核燃料的耗量与
//! 用微粒合成燃料（提议，见 `content.md` 占位项提议 C）、热锭只能进冷却位的去向检查。
//! 物品登记 id 与配方数据在分片 `endgame-cls-component-1`，本模块不读分片。

/// 一份材料折算的微份数，1 份 = 120 微份（见工业核心篇材料表）。
pub const MICRO_PER_UNIT: u32 = 120;
/// 合成一批星核燃料要的星核燃料原料份数（提议）。
pub const FEEDSTOCK_PER_BATCH: u64 = 100;
/// 合成一批星核燃料要的星际微粒份数（提议）。
pub const PARTICLES_PER_BATCH: u64 = 1;
/// 一批合成得到的星核燃料份数（提议）。
pub const FUEL_PER_BATCH: u64 = 50;
/// 调配 t7 催化前体时，每多少毫升耗 1 份微粒（提议）。
pub const T7_PRECURSOR_ML_PER_PARTICLE: u64 = 1_000;

/// 合金与陶瓷的固体形态；熔融形态属流体，不在本组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// 粉。
    Dust,
    /// 碎粉。
    TinyDust,
    /// 锭。
    Ingot,
    /// 板。
    Plate,
    /// 杆。
    Rod,
    /// 线。
    Wire,
    /// 齿轮。
    Gear,
    /// 管。
    Tube,
}

impl Form {
    /// 八种固体形态，顺序与登记册一致。
    pub const ALL: [Form; 8] = [
        Form::Dust,
        Form::TinyDust,
        Form::Ingot,
        Form::Plate,
        Form::Rod,
        Form::Wire,
        Form::Gear,
        Form::Tube,
    ];

    /// 含量，微份：粉、锭、板 120，碎粉 30，杆、线 60，管 240，齿轮 360。
    pub fn micro(self) -> u32 {
        match self {
            Form::Dust | Form::Ingot | Form::Plate => 120,
            Form::TinyDust => 30,
            Form::Rod | Form::Wire => 60,
            Form::Tube => 240,
            Form::Gear => 360,
        }
    }

    /// 登记 id 的形态后缀，如 `ingot`、`tiny_dust`。
    pub fn suffix(self) -> &'static str {
        match self {
            Form::Dust => "dust",
            Form::TinyDust => "tiny_dust",
            Form::Ingot => "ingot",
            Form::Plate => "plate",
            Form::Rod => "rod",
            Form::Wire => "wire",
            Form::Gear => "gear",
            Form::Tube => "tube",
        }
    }
}

/// 一条材料配方输入与输出的微份是否相等（守恒规则，无损工艺）。
pub fn conserves(inputs: &[(Form, u32)], outputs: &[(Form, u32)]) -> bool {
    let sum = |v: &[(Form, u32)]| {
        v.iter()
            .map(|&(f, n)| f.micro() as u64 * n as u64)
            .sum::<u64>()
    };
    sum(inputs) == sum(outputs)
}

/// 本组的三种合金。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alloy {
    /// 星熔合金，恒星熔炉产出。
    Stellar,
    /// 催化合金，催化熔炉主产物。
    Catalyst,
    /// 原初合金，集齐致密核加超高温材料合成。
    Primal,
}

impl Alloy {
    /// 加工档与物品档位：星熔 7、催化 6、原初 7。
    pub fn tier(self) -> u8 {
        match self {
            Alloy::Stellar | Alloy::Primal => 7,
            Alloy::Catalyst => 6,
        }
    }

    /// 某形态的登记 id，如 `base:stellar_alloy_ingot`。
    pub fn item_id(self, form: Form) -> String {
        let name = match self {
            Alloy::Stellar => "stellar",
            Alloy::Catalyst => "catalyst",
            Alloy::Primal => "primal",
        };
        format!("base:{name}_alloy_{}", form.suffix())
    }

    /// 该形态是否为热锭：只有星熔合金锭出炉时是热的。
    pub fn is_hot(self, form: Form) -> bool {
        self == Alloy::Stellar && form == Form::Ingot
    }
}

/// 物品的去处。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// 冷却位。
    Cooling,
    /// 普通仓库或物流。
    Storage,
}

/// 去向被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError {
    /// 热锭只能送入冷却位，不进普通仓库。
    HotIngot,
}

/// 检查某物品能否送往某去处。
pub fn route(alloy: Alloy, form: Form, dest: Dest) -> Result<(), RouteError> {
    if alloy.is_hot(form) && dest != Dest::Cooling {
        return Err(RouteError::HotIngot);
    }
    Ok(())
}

/// 恒星核心每分钟耗燃料份数：10 × k²，k 为燃烧档（不计节点节约）。
pub fn fuel_per_minute(level: u8) -> u64 {
    10 * level as u64 * level as u64
}

/// 库存燃料够烧多少毫秒（向下取整，不计节点节约）。燃烧档为 0 时返回 `None`。
pub fn runtime_ms(stock: u64, level: u8) -> Option<u64> {
    let per_min = fuel_per_minute(level);
    (per_min > 0).then(|| stock * 60_000 / per_min)
}

/// 一次合成燃料的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Synthesis {
    /// 合成的批数。
    pub batches: u64,
    /// 得到的星核燃料份数。
    pub fuel: u64,
    /// 剩余的原料份数。
    pub feedstock_left: u64,
    /// 剩余的微粒份数。
    pub particles_left: u64,
}

/// 用原料与微粒合成燃料：每批 100 份原料加 1 份微粒得 50 份燃料，取能凑出的最多批数（提议）。
pub fn synthesize(feedstock: u64, particles: u64) -> Synthesis {
    let batches = (feedstock / FEEDSTOCK_PER_BATCH).min(particles / PARTICLES_PER_BATCH);
    Synthesis {
        batches,
        fuel: batches * FUEL_PER_BATCH,
        feedstock_left: feedstock - batches * FEEDSTOCK_PER_BATCH,
        particles_left: particles - batches * PARTICLES_PER_BATCH,
    }
}

/// 调配催化前体耗的微粒份数：只有 t7 耗，每 1,000 毫升 1 份，不足 1,000 的零头不计（提议）。
pub fn precursor_particles(tier: u8, ml: u64) -> u64 {
    if tier == 7 {
        ml / T7_PRECURSOR_ML_PER_PARTICLE
    } else {
        0
    }
}
