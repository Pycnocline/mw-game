//! 只写下一拍与物品键，派生的区块索引、相位计数在载入时重建。

use super::{block, Chest, VacuumSite, VACUUM, WIDE_CARD_MAX};
use mw_save::{Reader, StateStore, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 1;

impl VacuumSite {
    /// 稳定坐标顺序输出，空名单与没有名单分别编码。游戏时间 0 不可能有首拍。
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u64(self.through);
        for pos in self.positions() {
            let c = self.get(pos).unwrap();
            let due = super::next(c.first, self.through).unwrap_or(0);
            w.pos(block(pos)).u64(due);
            if let Some(items) = &c.allow {
                w.u8(1 + items.len() as u8);
                for key in items.iter() {
                    w.str(key);
                }
            } else {
                w.u8(0);
            }
        }
        w.finish()
    }

    /// 验证全部记录后再替换。保留暂时不在当前物品表里的键，避免误放行。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("吸物箱版本不符".into());
        }
        let mut restored = Self {
            kind: self.kind,
            through: r.u64()?,
            ..Self::default()
        };
        while !r.is_empty() {
            let BlockPos { x, y, z } = r.pos()?;
            let pos = [x, y, z];
            let at = r.u64()?;
            if at != 0 && at <= restored.through {
                return Err("吸物箱下一拍已过期".into());
            }
            let n = usize::from(r.u8()?);
            if n > WIDE_CARD_MAX + 1 {
                return Err("吸物箱名单过长".into());
            }
            let mut items = Vec::new();
            for _ in 1..n {
                let key = r.str()?;
                if key.is_empty() || items.last().is_some_and(|k: &String| k.as_str() >= key) {
                    return Err("吸物箱名单键无效".into());
                }
                items.push(key.to_owned());
            }
            if !restored.register(Chest {
                pos,
                first: (at != 0).then_some(at),
                allow: (n > 0).then(|| items.into()),
            }) {
                return Err("吸物箱位置重复".into());
            }
        }
        *self = restored;
        Ok(())
    }

    pub(crate) fn persist(&self, store: &mut dyn StateStore) -> Result<(), String> {
        store
            .write_state(VACUUM, &self.save())
            .map_err(|e| format!("{VACUUM}：{e}"))
    }

    pub(crate) fn restore(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        if let Some(bytes) = store
            .read_state(VACUUM)
            .map_err(|e| format!("{VACUUM}：{e}"))?
        {
            self.load(&bytes).map_err(|e| format!("{VACUUM}：{e}"))?;
        }
        Ok(())
    }
}
