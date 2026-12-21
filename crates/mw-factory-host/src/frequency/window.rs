//! 同频窗口快照：未付费的手持入口不返回任何库存内容。
use super::{Hand, DATA_KEY, FREQ_CHEST_SLOTS, HAND};
use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::{Reader, Writer};

/// 从权威手持格读取同频袋，损坏的数据一律不当作新袋。
pub fn held_pouch(reg: &ItemRegistry, s: ItemStack) -> Option<Hand> {
    if reg.get(s.item).key != "freq_pouch" {
        return None;
    }
    let data = match s.data {
        Some(id) => Some(reg.try_item_data(id)?),
        None => None,
    };
    Hand::read(
        data.as_ref()
            .and_then(|m| m.get(DATA_KEY).map(Vec::as_slice)),
    )
}

/// 同频箱与手持袋共用的窗口内容，按格顺序列出有货的格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrequencyWindow {
    /// 当前设置；0 表示未设置。
    pub code: u16,
    /// 手持袋剩余电荷；实体箱没有此项。
    pub charge: Option<u8>,
    /// 当前玩家是否有这个频码的实体入口。
    pub paired: bool,
    /// 已授权库存，空库存是空表；未开袋为 None。
    pub stock: Option<Vec<(String, u32)>>,
}

impl FrequencyWindow {
    /// 同频窗口与其他工厂窗口按首字节区分。
    pub fn matches(data: &[u8]) -> bool {
        data.first() == Some(&b'F')
    }

    /// 工厂窗口查询的规范字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(b'F')
            .u8(1)
            .u32(self.code.into())
            .u8(self.charge.unwrap_or(u8::MAX))
            .u8(self.paired.into());
        if let Some(slots) = &self.stock {
            w.u8(slots.len() as u8);
            for (k, n) in slots {
                w.str(k).u32(*n);
            }
        }
        w.finish()
    }

    /// 还原窗口，拒绝无效的频码、授权标记、数量或格数。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != b'F' || r.u8()? != 1 {
            return Err("不是同频窗口".into());
        }
        let code = r.u32()?;
        let raw = r.u8()?;
        let charge = (raw != u8::MAX).then_some(raw);
        let flag = r.u8()?;
        let paired = flag == 1;
        if code > 999
            || charge.is_some_and(|n| n > super::FULL)
            || flag > 1
            || (paired && code == 0)
        {
            return Err("同频窗口状态无效".into());
        }
        let stock = if r.is_empty() {
            None
        } else {
            let n = r.u8()?;
            if !paired || usize::from(n) > FREQ_CHEST_SLOTS {
                return Err("同频库存无效".into());
            }
            let mut rows = Vec::new();
            for _ in 0..n {
                let key = r.str()?;
                let count = r.u32()?;
                if key.is_empty() || count == 0 {
                    return Err("同频货物无效".into());
                }
                rows.push((key.to_owned(), count));
            }
            Some(rows)
        };
        if !r.is_empty() {
            return Err("同频窗口含多余数据".into());
        }
        Ok(Self {
            code: code as u16,
            charge,
            paired,
            stock,
        })
    }
}

impl crate::FactoryState {
    /// 宿主已核对实体箱方块或手持物。私人库存只按当前玩家编号查找。
    pub fn frequency_window(
        &self,
        player: u64,
        now: u64,
        pos: [i32; 3],
        hand: Option<Hand>,
    ) -> Option<FrequencyWindow> {
        let f = &self.frequencies;
        let (code, charge, allowed) = if pos == HAND {
            let h = hand?;
            (h.code, Some(h.charge), f.access(player, now, h))
        } else {
            let code = match f.pairs.get(&super::entry_key(pos)) {
                Some(&(owner, code)) if owner == player => code,
                Some(_) => return None,
                None => 0,
            };
            (code, None, true)
        };
        let account = f.active((player, code));
        let stock = account.filter(|_| allowed).map(|s| {
            s.slots
                .slots()
                .iter()
                .flatten()
                .map(|st| (self.industry.items().get(st.item).key.clone(), st.count))
                .collect()
        });
        Some(FrequencyWindow {
            code,
            charge,
            paired: account.is_some(),
            stock,
        })
    }
}
