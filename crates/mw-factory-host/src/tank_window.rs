//! 储罐窗口的内容：看着的那个罐所在的竖向连柱，自下而上每格的液体与容量。
//!
//! 与 [`crate::MachineWindow`]、[`crate::PipeWindow`] 走同一条窗口查询，靠首字节区分：
//! 机器窗口首字节是版本号，管件窗口是 `P`，这里是 [`TAG`]。窗口只读，不产生命令。

use crate::FactoryState;
use mw_world::{BlockPos, World};

/// 首字节标记。
pub const TAG: u8 = b'K';

/// 连柱里的一格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TankCell {
    /// 液体登记键（不带 `base:` 前缀）；空罐为 `None`。
    pub fluid: Option<String>,
    /// 现量，毫升。
    pub amount: u32,
    /// 容量，毫升。
    pub capacity: u32,
}

/// 一根储罐连柱的窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TankWindow {
    /// 工厂域修订。
    pub rev: u64,
    /// 玩家看着的是 `cells` 里的第几格。
    pub at: u8,
    /// 连柱各格，自下而上。
    pub cells: Vec<TankCell>,
}

impl TankWindow {
    /// 这段字节是不是储罐窗口。
    pub fn is_tank(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 整根连柱的存量合计（毫升）。
    pub fn total(&self) -> u64 {
        self.cells.iter().map(|c| u64::from(c.amount)).sum()
    }

    /// 整根连柱的容量合计（毫升）。
    pub fn capacity(&self) -> u64 {
        self.cells.iter().map(|c| u64::from(c.capacity)).sum()
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG];
        out.extend(self.rev.to_le_bytes());
        out.push(self.at);
        out.push(self.cells.len() as u8);
        for c in &self.cells {
            let key = c.fluid.as_deref().unwrap_or("");
            out.extend((key.len() as u16).to_le_bytes());
            out.extend(key.as_bytes());
            out.extend(c.amount.to_le_bytes());
            out.extend(c.capacity.to_le_bytes());
        }
        out
    }

    /// 解码并拒绝截断、错误标记、越界的所在格与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("储罐窗口被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != TAG {
            return Err("不是储罐窗口".into());
        }
        let rev = u64::from_le_bytes(take(8)?.try_into().map_err(|_| "长度")?);
        let at = take(1)?[0];
        let count = take(1)?[0];
        let mut cells = Vec::new();
        for _ in 0..count {
            let len = u16::from_le_bytes(take(2)?.try_into().map_err(|_| "长度")?) as usize;
            let key = std::str::from_utf8(take(len)?).map_err(|_| "液体名不是文本")?;
            let amount = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            let capacity = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            if amount > capacity {
                return Err("储罐存量超过容量".into());
            }
            cells.push(TankCell {
                fluid: (!key.is_empty()).then(|| key.to_owned()),
                amount,
                capacity,
            });
        }
        if !r.is_empty() {
            return Err("储罐窗口有多余字节".into());
        }
        if usize::from(at) >= cells.len() {
            return Err("储罐窗口的所在格越界".into());
        }
        Ok(Self { rev, at, cells })
    }
}

impl FactoryState {
    /// `pos` 所在储罐连柱的窗口内容；那里不是储罐为 `None`。只读，`rev` 由宿主传入。
    pub fn tank_window(&self, world: &World, pos: BlockPos, rev: u64) -> Option<TankWindow> {
        self.tank_window_for(world, pos, rev, |_| true)
    }

    /// 连柱内的每个罐独立鉴权，未授权的格不出现在窗口或合计里。
    pub fn tank_window_for(
        &self,
        world: &World,
        pos: BlockPos,
        rev: u64,
        allowed: impl Fn([i32; 3]) -> bool,
    ) -> Option<TankWindow> {
        let mut column = self.tanks.peek_column(world, pos);
        column.retain(|c| allowed([c.pos.x, c.pos.y, c.pos.z]));
        let at = column.iter().position(|c| c.pos == pos)?;
        let cells = column
            .iter()
            .map(|c| {
                let fluid = c
                    .contents
                    .and_then(|(f, _)| self.industry.fluid_key(f))
                    .map(str::to_owned);
                TankCell {
                    fluid,
                    amount: c.contents.map_or(0, |(_, n)| n),
                    capacity: c.capacity,
                }
            })
            .collect();
        Some(TankWindow {
            rev,
            at: at as u8,
            cells,
        })
    }
}
