//! 制作处理器：相邻方块组成，处理核决定并发，暂存块决定任务量。

/// 处理核 1 至 4 级的并发：1、2、4、8。
pub fn core_parallel(tier: u8) -> u32 {
    match tier {
        1..=4 => 1 << (tier - 1),
        _ => 0,
    }
}

/// 暂存块 1 至 4 级的物品容量：64、256、1,024、4,096 件。
pub fn buffer_items(tier: u8) -> u64 {
    match tier {
        1..=4 => 64 * 4u64.pow(u32::from(tier) - 1),
        _ => 0,
    }
}

/// 每块暂存块另外提供的流体暂存。
pub const BUFFER_FLUID_ML: u64 = 8_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Processor {
    /// 同时在加工中的批次数。
    pub parallel: u32,
    pub item_buffer: u64,
    pub fluid_buffer: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortage {
    /// 没有处理核，不能做任务。
    NoCore,
    /// 任务量超过暂存总量。
    ItemBuffer {
        short: u64,
    },
    FluidBuffer {
        short: u64,
    },
}

impl Processor {
    /// 由各块的级别汇总。传入的是每块的级别。
    pub fn from_tiers(cores: &[u8], buffers: &[u8]) -> Self {
        Self {
            parallel: cores.iter().map(|&t| core_parallel(t)).sum(),
            item_buffer: buffers.iter().map(|&t| buffer_items(t)).sum(),
            fluid_buffer: BUFFER_FLUID_ML
                * buffers.iter().filter(|&&t| (1..=4).contains(&t)).count() as u64,
        }
    }

    /// 任务量和流体量是否放得下，放不下时给出缺多少。
    pub fn check(&self, volume: u64, fluid: u64) -> Result<(), Shortage> {
        if self.parallel == 0 {
            return Err(Shortage::NoCore);
        }
        if volume > self.item_buffer {
            return Err(Shortage::ItemBuffer {
                short: volume - self.item_buffer,
            });
        }
        if fluid > self.fluid_buffer {
            return Err(Shortage::FluidBuffer {
                short: fluid - self.fluid_buffer,
            });
        }
        Ok(())
    }
}
