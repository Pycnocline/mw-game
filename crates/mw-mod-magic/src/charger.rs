//! 充谐台站点：按每秒 10 谐从贴着的设备收四种基谐，存在台上，等手持谐导棒来取。
//!
//! 速率取自 `mw-gear::magic_wand_industrial_assembly`，台上容量是暂定值。供料走站点的
//! [`Needs`] 接口：一次只要一种，取不到就轮到下一种。站点命令：
//! - `fill 谐质 数量`：宿主供料，输出实际收下的量（4 字节小端）；只收四种基谐；
//! - `take 刚 流 炽 蚀`：从台上取走这些量给谐导棒，任一种不够就整条拒绝。

use crate::tuning::CHARGER_CAP;
use mw_gear::magic_wand_industrial_assembly::{BASES, CHARGE_PER_S};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::{next_second, parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const CHARGER_ID: &str = "base:essence_charger_site";

/// 充谐台的只读视图，也是站点状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChargerView {
    /// 台上的刚、流、炽、蚀。
    pub stock: [u32; 4],
    /// 本秒还能收多少。
    allowance: u32,
    /// 现在要哪一种。
    want: u8,
}

impl ChargerView {
    fn room(&self, i: usize) -> u32 {
        CHARGER_CAP.saturating_sub(self.stock[i])
    }

    fn full(&self) -> bool {
        (0..4).all(|i| self.room(i) == 0)
    }

    /// 从 `from` 起第一个没满的下标。
    fn next_open(&self, from: u8) -> u8 {
        (0..4)
            .map(|d| (from + d) % 4)
            .find(|&i| self.room(usize::from(i)) > 0)
            .unwrap_or(0)
    }
}

impl Needs for ChargerView {
    fn need(&self) -> Option<(String, u32)> {
        let i = usize::from(self.want);
        let n = self.allowance.min(self.room(i));
        (n > 0).then(|| (BASES[i].to_owned(), n))
    }
}

impl Site for ChargerView {
    const ID: &'static str = CHARGER_ID;
    type View = ChargerView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("fill", [e, n]) => {
                let i = BASES.iter().position(|b| b == e).ok_or("只收四种基谐")?;
                let got = parse::<u32>(n)?.min(self.room(i)).min(self.allowance);
                self.stock[i] += got;
                self.allowance -= got;
                Ok(got.to_le_bytes().to_vec())
            }
            ("take", [a, b, c, d]) => {
                let mut left = self.stock;
                for (have, n) in left.iter_mut().zip([a, b, c, d]) {
                    *have = have.checked_sub(parse(n)?).ok_or("台上的谐质不够")?;
                }
                self.stock = left;
                Ok(Vec::new())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        (!self.full()).then(|| next_second(now)).flatten()
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        // 一秒一份额度，用不掉不攒；换一种要。
        let before = *self;
        self.allowance = CHARGE_PER_S;
        self.want = self.next_open((self.want + 1) % 4);
        before != *self
    }

    fn view(&self) -> Self {
        *self
    }

    fn encode(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.stock.iter().flat_map(|n| n.to_le_bytes()).collect();
        out.extend(self.allowance.to_le_bytes());
        out.push(self.want);
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "充谐台存档无效";
        if bytes.len() != 21 || bytes[20] > 3 {
            return Err(BAD.into());
        }
        let word =
            |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let view = ChargerView {
            stock: std::array::from_fn(|i| word(i * 4)),
            allowance: word(16),
            want: bytes[20],
        };
        if view.stock.iter().any(|&n| n > CHARGER_CAP) || view.allowance > CHARGE_PER_S {
            return Err(BAD.into());
        }
        Ok(view)
    }
}
