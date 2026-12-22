//! 天体解析炉（终局 01）：一份区域样本换一整套区域资源。
//!
//! 不判定成败。每批按产出率结算每种产物，不足一份的部分以千分之一份留作余量，
//! 下一批累加，所以长期产量精确等于满额乘以产出率。

use crate::Key;

/// 工质气体每批消耗，毫升。
pub const WORKING_FLUID_ML: u64 = 100_000;
/// 完工后返还的高温工质，毫升。
pub const RETURN_FLUID_ML: u64 = 80_000;
/// 基础批时长，毫秒。
pub const BASE_BATCH_MS: u32 = 600_000;

/// 三类环的级别。压缩环 1 到 3，时滞环与稳定环 0 到 3。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rings {
    pub compress: u8,
    pub lag: u8,
    pub stable: u8,
}

impl Rings {
    /// 级别超出范围时返回 `None`。
    pub fn new(compress: u8, lag: u8, stable: u8) -> Option<Self> {
        let ok = (1..=3).contains(&compress) && lag <= 3 && stable <= 3;
        ok.then_some(Self {
            compress,
            lag,
            stable,
        })
    }

    /// 每批时长，整数毫秒。
    pub fn batch_ms(&self) -> u32 {
        BASE_BATCH_MS / (1 + self.lag as u32)
    }

    /// 产出率，千分之几：700 + 100 × 稳定环。
    pub fn yield_permille(&self) -> u32 {
        700 + 100 * self.stable as u32
    }

    /// 运行功率，每秒单位数：1,000 × (1 + 压缩 + 时滞 + 稳定)。
    pub fn power_per_s(&self) -> u64 {
        1_000 * (1 + self.compress as u64 + self.lag as u64 + self.stable as u64)
    }

    /// 每批耗能（单位）。
    pub fn batch_energy(&self) -> u64 {
        self.power_per_s() * self.batch_ms() as u64 / 1000
    }
}

/// 样本产出表的一行：一份样本的满额产出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Yield {
    pub item: Key,
    pub full: u32,
}

/// 一类区域样本：等级与满额产出表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleKind {
    pub item: Key,
    pub level: u8,
    pub yields: Vec<Yield>,
}

/// 开工时调用方给出的库存视图。
#[derive(Clone, Copy, Debug)]
pub struct Intake {
    /// 输入口里这类样本的数量。
    pub samples: u32,
    /// 工质罐里的气体，毫升。
    pub working_ml: u64,
    /// 高温工质出口罐的剩余空间，毫升。
    pub out_space_ml: u64,
}

/// 开不了工的原因，订单直接显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// 结构等级低于样本等级。
    LevelTooLow { need: u8, have: u8 },
    /// 样本不足，缺几份。
    Samples { missing: u32 },
    /// 工质不足，缺几毫升。
    WorkingFluid { missing_ml: u64 },
    /// 高温工质出口罐空间不足，缺几毫升。
    OutputSpace { missing_ml: u64 },
    /// 已有批次在制。
    Busy,
}

/// 一次开工要从库存扣除的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub samples: u32,
    pub working_ml: u64,
}

/// 一批完工的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub products: Vec<(Key, u32)>,
    pub return_ml: u64,
}

/// 在制批次：开工时锁定的环级别与已走的毫秒数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub rings: Rings,
    pub progress_ms: u32,
}

/// 可存档的全部状态。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Saved {
    pub active: Option<Active>,
    /// 每种产物的余量，千分之一份，与产出表同序。
    pub remainders: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Resolver {
    rings: Rings,
    structure_level: u8,
    kind: SampleKind,
    remainders: Vec<u32>,
    active: Option<Active>,
}

impl Resolver {
    pub fn new(rings: Rings, structure_level: u8, kind: SampleKind) -> Self {
        let remainders = vec![0; kind.yields.len()];
        Self {
            rings,
            structure_level,
            kind,
            remainders,
            active: None,
        }
    }

    pub fn rings(&self) -> Rings {
        self.rings
    }

    pub fn active(&self) -> Option<Active> {
        self.active
    }

    /// 换环。只影响此后开工的批次，在制批次保持开工时锁定的级别。
    pub fn set_rings(&mut self, rings: Rings) {
        self.rings = rings;
    }

    /// 检查能否开工，不改变任何状态。缺口按等级、样本、工质、出口空间的顺序报告。
    pub fn check(&self, intake: &Intake) -> Result<Draw, Blocked> {
        if self.active.is_some() {
            return Err(Blocked::Busy);
        }
        if self.structure_level < self.kind.level {
            return Err(Blocked::LevelTooLow {
                need: self.kind.level,
                have: self.structure_level,
            });
        }
        let n = self.rings.compress as u32;
        if intake.samples < n {
            return Err(Blocked::Samples {
                missing: n - intake.samples,
            });
        }
        if intake.working_ml < WORKING_FLUID_ML {
            return Err(Blocked::WorkingFluid {
                missing_ml: WORKING_FLUID_ML - intake.working_ml,
            });
        }
        if intake.out_space_ml < RETURN_FLUID_ML {
            return Err(Blocked::OutputSpace {
                missing_ml: RETURN_FLUID_ML - intake.out_space_ml,
            });
        }
        Ok(Draw {
            samples: n,
            working_ml: WORKING_FLUID_ML,
        })
    }

    /// 开工：通过检查后进入在制，返回要扣的库存。失败时什么都不扣。
    pub fn start(&mut self, intake: &Intake) -> Result<Draw, Blocked> {
        let draw = self.check(intake)?;
        self.active = Some(Active {
            rings: self.rings,
            progress_ms: 0,
        });
        Ok(draw)
    }

    /// 推进 `dt_ms` 毫秒。`powered` 为假时进度保持不动。
    /// 返回未用完的毫秒数（批次完工时才非零），以及完工的批次。
    pub fn advance(&mut self, dt_ms: u32, powered: bool) -> (u32, Option<Batch>) {
        let Some(a) = self.active.as_mut() else {
            return (dt_ms, None);
        };
        if !powered {
            return (0, None);
        }
        let need = a.rings.batch_ms() - a.progress_ms;
        if dt_ms < need {
            a.progress_ms += dt_ms;
            return (0, None);
        }
        let rings = a.rings;
        self.active = None;
        (dt_ms - need, Some(self.finish(rings)))
    }

    fn finish(&mut self, rings: Rings) -> Batch {
        let n = rings.compress as u64;
        let rate = rings.yield_permille() as u64;
        let mut products = Vec::new();
        for (y, rem) in self.kind.yields.iter().zip(self.remainders.iter_mut()) {
            let total = y.full as u64 * n * rate + *rem as u64;
            *rem = (total % 1000) as u32;
            products.push((y.item, (total / 1000) as u32));
        }
        Batch {
            products,
            return_ml: RETURN_FLUID_ML,
        }
    }

    pub fn save(&self) -> Saved {
        Saved {
            active: self.active,
            remainders: self.remainders.clone(),
        }
    }

    /// 读档。余量条数与产出表不符时拒绝，返回 `false`。
    pub fn load(&mut self, saved: &Saved) -> bool {
        if saved.remainders.len() != self.remainders.len() {
            return false;
        }
        self.active = saved.active;
        self.remainders = saved.remainders.clone();
        true
    }
}
