//! 蒸汽口：堆壳里散热片带不走的热拿去烧蒸汽。
//!
//! 定义在整数毫秒上：每一毫秒先算燃料棒与散热片（和没有蒸汽口时一样），再由蒸汽口从堆壳取热，
//! 取多少是“口的上限、堆壳现有的热、水和蒸汽罐还容得下的热”三者的最小值。推进时按段合并这些毫秒，
//! 所以一次推进多久都得到同样的堆壳热量与取热量。

/// 一段推进里蒸汽口能用的量，单位都是 1/24 毫热。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteamDraw {
    /// 每毫秒最多取走的热。
    pub max_per_ms_x24: u64,
    /// 这段时间里总共最多取走的热（由水量和蒸汽罐空位折算）。
    pub budget_x24: u64,
}

/// 接下来若干毫秒里每毫秒取走多少热、能这样持续多少毫秒（`None` 为不限）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Take {
    pub per_ms: u64,
    pub ms: Option<u64>,
}

impl SteamDraw {
    /// `shell` 是堆壳现有的热，`heat` 是燃料棒与散热片每毫秒给堆壳的净热。返回的毫秒数至少为 1。
    pub(super) fn take(&self, shell: i64, heat: i64) -> Take {
        let cap = self.max_per_ms_x24.min(self.budget_x24);
        let within = shell.saturating_add(heat).max(0).unsigned_abs();
        if cap == 0 {
            return Take {
                per_ms: 0,
                ms: None,
            };
        }
        if within < cap {
            // 堆壳见底：这一毫秒有多少取多少；堆壳本来就空时，之后每毫秒都是这样。
            let ms = (shell > 0).then_some(1);
            return Take {
                per_ms: within,
                ms: match self.budget_x24.checked_div(within) {
                    Some(n) => Some(ms.unwrap_or(n)),
                    None => ms,
                },
            };
        }
        let budget_ms = self.budget_x24 / cap;
        // 取得比进得多时，堆壳还够按上限取几毫秒。
        let drop = i128::from(cap) - i128::from(heat);
        let shell_ms = if drop > 0 {
            u64::try_from(i128::from(shell) / drop).unwrap_or(u64::MAX)
        } else {
            u64::MAX
        };
        Take {
            per_ms: cap,
            ms: Some(budget_ms.min(shell_ms).max(1)),
        }
    }
}
