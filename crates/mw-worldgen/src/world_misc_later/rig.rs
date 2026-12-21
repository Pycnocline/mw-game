//! 隧道采矿机、采矿机底座、平台与钻机能量口，以及采掘相关奖杯条件。

/// 隧道采矿机每块耗时（毫秒），一、二、三级为 4、2、1 秒；其他档位返回 `None`。
pub const fn tunnel_block_ms(tier: u8) -> Option<u64> {
    match tier {
        1 => Some(4000),
        2 => Some(2000),
        3 => Some(1000),
        _ => None,
    }
}

/// 隧道采矿机能挖的对象：只采矿体与零散矿点。
pub const fn tunnel_can_mine(is_deposit_or_scatter: bool) -> bool {
    is_deposit_or_scatter
}

/// 采矿机底座：决定朝向与起点，输出口在底座上。朝向用水平四向编号 0 至 3。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mount {
    /// 起点方块坐标。
    pub origin: [i64; 3],
    /// 朝向 0 至 3：+x、+z、-x、-z。
    pub facing: u8,
}

impl Mount {
    /// 向前掘进第 `n` 块（从 1 起）的坐标；朝向非法返回 `None`。
    pub fn cell(&self, n: i64) -> Option<[i64; 3]> {
        let (dx, dz) = match self.facing {
            0 => (1, 0),
            1 => (0, 1),
            2 => (-1, 0),
            3 => (0, -1),
            _ => return None,
        };
        Some([
            self.origin[0] + dx * n,
            self.origin[1],
            self.origin[2] + dz * n,
        ])
    }
}

/// 隧道采矿机：按固定节拍前进，缺电暂停并保留当前块进度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TunnelMiner {
    /// 档位 1 至 3。
    pub tier: u8,
    /// 当前块已累计的毫秒。
    pub progress_ms: u64,
    /// 已掘进的块数。
    pub mined: u32,
}

impl TunnelMiner {
    /// 新建，档位非法返回 `None`。
    pub fn new(tier: u8) -> Option<Self> {
        tunnel_block_ms(tier).map(|_| Self {
            tier,
            progress_ms: 0,
            mined: 0,
        })
    }
    /// 推进 `dt_ms` 毫秒；缺电时只保留进度，不推进。返回本次新完成的块数。
    pub fn advance(&mut self, powered: bool, dt_ms: u64) -> u32 {
        if !powered {
            return 0;
        }
        let per = tunnel_block_ms(self.tier).unwrap_or(u64::MAX);
        self.progress_ms += dt_ms;
        let done = (self.progress_ms / per) as u32;
        self.progress_ms %= per;
        self.mined += done;
        done
    }
}

/// 平台能量口：缺电时当前块进度保留，来电后继续。返回新的进度。
pub fn port_progress(progress_ms: u64, powered: bool, dt_ms: u64) -> u64 {
    if powered {
        progress_ms + dt_ms
    } else {
        progress_ms
    }
}

/// 钻机能量口等级：设备档位越高，能量口等级越高，一档对一档。
pub const fn drill_port_level(device_tier: u8) -> u8 {
    device_tier
}

/// 首次平台采掘奖杯：用采掘平台把一层矿体清空并回填。
pub const fn first_rig_trophy(layer_cleared: bool, backfilled: bool) -> bool {
    layer_cleared && backfilled
}
