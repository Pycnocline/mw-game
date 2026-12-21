//! 改装台与精密改装套件：消耗 1 个套件，60 秒为工具加 1 个改装槽，每把工具限一次，需供电。

/// 一次改装所需的游戏毫秒（60 秒）。
pub const MOD_BENCH_MS: u32 = 60_000;

/// 工具的改装状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolMods {
    /// 通过改装台增加的改装槽数。
    pub extra_slots: u32,
    /// 是否已改装过（每把工具限一次）。
    pub modded: bool,
}

/// 开始改装失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartError {
    /// 没有精密改装套件。
    NoKit,
    /// 这把工具已经改装过。
    AlreadyModded,
    /// 改装台正在工作。
    Busy,
}

/// 改装台。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModBench {
    progress_ms: Option<u32>,
}

impl ModBench {
    /// 开始改装：校验后立即消耗 1 个套件（`kits` 减一）。
    pub fn start(&mut self, tool: &ToolMods, kits: &mut u32) -> Result<(), StartError> {
        if self.progress_ms.is_some() {
            return Err(StartError::Busy);
        }
        if tool.modded {
            return Err(StartError::AlreadyModded);
        }
        if *kits == 0 {
            return Err(StartError::NoKit);
        }
        *kits -= 1;
        self.progress_ms = Some(0);
        Ok(())
    }

    /// 推进游戏时间：只有供电时才计时；满 [`MOD_BENCH_MS`] 后给工具加 1 个槽并标记已改装，返回是否完成。
    pub fn advance(&mut self, dt_ms: u32, powered: bool, tool: &mut ToolMods) -> bool {
        let Some(p) = self.progress_ms.as_mut() else {
            return false;
        };
        if powered {
            *p = (*p + dt_ms).min(MOD_BENCH_MS);
        }
        if *p < MOD_BENCH_MS {
            return false;
        }
        tool.extra_slots += 1;
        tool.modded = true;
        self.progress_ms = None;
        true
    }

    /// 当前已累计的毫秒数；空闲为 `None`。
    pub fn progress_ms(&self) -> Option<u32> {
        self.progress_ms
    }
}
