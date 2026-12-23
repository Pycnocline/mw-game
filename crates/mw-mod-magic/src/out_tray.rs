//! 站点里做好、等宿主搬进出货盘的东西。缝纫台与富集台共用。

use std::collections::BTreeMap;

/// 物品名到件数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutTray(BTreeMap<String, u32>);

impl OutTray {
    /// 加 `n` 件；零件不记。
    pub(crate) fn add(&mut self, item: &str, n: u32) {
        if n > 0 {
            *self.0.entry(item.to_owned()).or_default() += n;
        }
    }

    /// 宿主取走 `n` 件，不够整条拒绝。
    pub(crate) fn unload(&mut self, item: &str, n: u32) -> Result<(), String> {
        let have = self.0.get(item).copied().unwrap_or(0);
        let left = have.checked_sub(n).ok_or("没有那么多可取")?;
        if left == 0 {
            self.0.remove(item);
        } else {
            self.0.insert(item.to_owned(), left);
        }
        Ok(())
    }

    pub(crate) fn stock(&self) -> Vec<(String, u64)> {
        self.0
            .iter()
            .map(|(i, n)| (i.clone(), u64::from(*n)))
            .collect()
    }

    pub(crate) fn encode(&self) -> String {
        let rows: Vec<String> = self.0.iter().map(|(i, n)| format!("{i}={n}")).collect();
        rows.join(",")
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let mut out = Self::default();
        for row in text.split(',').filter(|r| !r.is_empty()) {
            let (item, n) = row.split_once('=')?;
            out.add(item, n.parse().ok()?);
        }
        Some(out)
    }
}
