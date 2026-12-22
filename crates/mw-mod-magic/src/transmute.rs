//! 缓转台站点：无需供电，每 10 秒按配方把同层相邻 8 格里的一个方块转换一次。
//!
//! 规则取自 `mw-rites` 的 `Transmuter`（扫描顺序固定，一个周期只转一格，没有可转的就作废）。
//! 站点不碰世界：到期后经请求箱读 8 格，再带 `expect` 写一格（见 `mw_runtime::sites::world_link`）。
//! 欠下的周期记在站点里，所以一次推进很长时间与分多次推进转换次数相同（欠账有上限）。
//!
//! 站点命令只有宿主答复用的 `world 编号 方块名…` 与 `done 编号 0|1`。拆除回执 `converted=…`。

use crate::tuning::{TRANSMUTE_OWED_CAP, TRANSMUTE_RECIPES};
use mw_rites::magic_ritual_circles_later::{Transmuter, TRANSMUTE_MS, TRANSMUTE_NEIGHBOURS};
use mw_runtime::sites::world_link::{Outbox, WorldRequest, WorldRequests};
use mw_runtime::sites::Site;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const TRANSMUTE_ID: &str = "base:slow_transmuter_site";

/// 同层相邻 8 格，扫描顺序即转换优先级。
const AROUND: [[i32; 3]; TRANSMUTE_NEIGHBOURS] = [
    [-1, 0, -1],
    [0, 0, -1],
    [1, 0, -1],
    [-1, 0, 0],
    [1, 0, 0],
    [-1, 0, 1],
    [0, 0, 1],
    [1, 0, 1],
];

/// 缓转台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransmuteView {
    /// 累计转换成功的格数。
    pub converted: u32,
    /// 到期还没处理的周期数。
    pub owed: u32,
    /// 挂着的世界请求。
    pub requests: Vec<WorldRequest>,
}

impl WorldRequests for TransmuteView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

/// 一座缓转台。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlowTransmuter {
    timer_ms: u64,
    owed: u32,
    converted: u32,
    out: Outbox,
}

impl SlowTransmuter {
    /// 欠着周期且没有挂着的请求时排下一条读请求。
    fn refill(&mut self) {
        if self.owed > 0 && self.out.pending().is_empty() {
            // 请求箱空着，排队不会失败。
            let _ = self.out.read(AROUND.to_vec());
        }
    }

    fn on_read(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.out.take_read(args)?;
        self.owed = self.owed.saturating_sub(1);
        let before: [String; TRANSMUTE_NEIGHBOURS] =
            names.try_into().map_err(|_| "答复应有 8 格")?;
        let mut after = before.clone();
        match Transmuter::default()
            .step(TRANSMUTE_MS, &mut after, TRANSMUTE_RECIPES)
            .first()
        {
            Some((i, to)) => {
                self.out.write(offsets[*i], to, Some(&before[*i]))?;
            }
            // 周围没有可转的方块：欠下的周期一起作废。
            None => self.owed = 0,
        }
        Ok(())
    }
}

impl Site for SlowTransmuter {
    const ID: &'static str = TRANSMUTE_ID;
    type View = TransmuteView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match op {
            "world" => self.on_read(args)?,
            "done" => {
                if self.out.take_write(args)?.1 {
                    self.converted = self.converted.saturating_add(1);
                }
            }
            _ => return Err("缓转台不认识的操作".into()),
        }
        self.refill();
        Ok(Vec::new())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(TRANSMUTE_MS - self.timer_ms)
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let total = self.timer_ms + (to - from);
        self.timer_ms = total % TRANSMUTE_MS;
        let periods = u32::try_from(total / TRANSMUTE_MS).unwrap_or(u32::MAX);
        if periods == 0 {
            return false;
        }
        self.owed = self.owed.saturating_add(periods).min(TRANSMUTE_OWED_CAP);
        self.refill();
        true
    }

    fn view(&self) -> TransmuteView {
        TransmuteView {
            converted: self.converted,
            owed: self.owed,
            requests: self.out.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut b = self.timer_ms.to_le_bytes().to_vec();
        b.extend(self.owed.to_le_bytes());
        b.extend(self.converted.to_le_bytes());
        self.out.encode_into(&mut b);
        b
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (head, mut rest) = bytes.split_at_checked(16).ok_or("缓转台存档过短")?;
        let timer_ms = u64::from_le_bytes(head[..8].try_into().map_err(|_| "长度错误")?);
        let owed = u32::from_le_bytes(head[8..12].try_into().map_err(|_| "长度错误")?);
        let converted = u32::from_le_bytes(head[12..].try_into().map_err(|_| "长度错误")?);
        if timer_ms >= TRANSMUTE_MS || owed > TRANSMUTE_OWED_CAP {
            return Err("缓转台存档数值越界".into());
        }
        let out = Outbox::decode_from(&mut rest)?;
        if !rest.is_empty() {
            return Err("缓转台存档有多余字节".into());
        }
        Ok(Self {
            timer_ms,
            owed,
            converted,
            out,
        })
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(format!("converted={}", self.converted).into_bytes())
    }
}
