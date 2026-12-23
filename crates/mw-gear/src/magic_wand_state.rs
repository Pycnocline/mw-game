//! 一根谐导棒随物品带着的状态：四种基谐存量与棒头。写进物品附加数据的 [`WAND_KEY`] 键。
//!
//! 档位由物品键决定（`base:wand_t1` 至 `t3`），不进字节。棒身只影响外观与耐久，现在没有耐久，不记。

use crate::magic_wand_industrial_assembly::{decl, Focus, WANDS};

/// 物品附加数据里存放谐导棒状态的键。
pub const WAND_KEY: &str = "magic.wand";

/// 三种棒头，下标加一即存档编号。
pub const FOCUSES: [Focus; 3] = [Focus::Mend, Focus::Grow, Focus::Gather];

/// 谐导棒物品键的档位；不是谐导棒为 `None`。
pub fn wand_tier(item: &str) -> Option<u8> {
    WANDS
        .iter()
        .find(|w| bare(w.id) == bare(item))
        .map(|w| w.tier)
}

/// 棒头物品键对应的棒头。
pub fn focus_of(item: &str) -> Option<Focus> {
    FOCUSES.into_iter().find(|f| bare(f.id()) == bare(item))
}

/// 物品表里的键不带 `base:`。
fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

/// 一根棒的状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WandState {
    /// 刚、流、炽、蚀存量。
    pub stock: [u32; 4],
    /// 装着的棒头。
    pub focus: Option<Focus>,
}

impl WandState {
    /// 读附加数据；没有数据或字节不对按空棒算。
    pub fn decode(bytes: Option<&[u8]>) -> Self {
        let Some(bytes) = bytes.filter(|b| b.len() == 17) else {
            return Self::default();
        };
        let mut stock = [0; 4];
        for (s, c) in stock.iter_mut().zip(bytes[1..].chunks_exact(4)) {
            *s = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        }
        let focus = usize::from(bytes[0])
            .checked_sub(1)
            .and_then(|i| FOCUSES.get(i).copied());
        Self { stock, focus }
    }

    /// 写成附加数据；空棒没有数据，和刚做出来的一样。
    pub fn encode(&self) -> Option<Vec<u8>> {
        if *self == Self::default() {
            return None;
        }
        let n = self
            .focus
            .and_then(|f| FOCUSES.iter().position(|x| *x == f));
        let mut out = vec![n.map_or(0, |i| i as u8 + 1)];
        out.extend(self.stock.iter().flat_map(|s| s.to_le_bytes()));
        Some(out)
    }

    /// `tier` 档的棒每种基谐从 `offer` 里还能收多少。
    pub fn room(&self, tier: u8, offer: [u32; 4]) -> [u32; 4] {
        let cap = decl(tier).map_or(0, |d| d.capacity);
        std::array::from_fn(|i| offer[i].min(cap.saturating_sub(self.stock[i])))
    }

    /// 按装着的棒头扣一次消耗；没有棒头或存量不足返回 `None`，什么都不扣。
    pub fn spend(&self) -> Option<(Focus, Self)> {
        let focus = self.focus?;
        let (base, n) = focus.cost();
        let mut next = *self;
        next.stock[base] = next.stock[base].checked_sub(n)?;
        Some((focus, next))
    }
}
