//! 联机终端页：把服务端发来的内容按本机的名称、查询条件排成行。

use crate::game::VoxelGame;
use crate::{VaultFilter, VaultLine};
use mw_world::BlockRegistry;

/// 服务端发来的一行库存：登记键、是否流体、数量、能否下单做。
pub type OnlineLine<'a> = (&'a str, bool, u64, bool);

impl VoxelGame {
    /// 把服务端的库存行按 `f` 过滤排序。本机物品表里没有的物品略过。
    pub fn online_vault_lines<'a>(
        &self,
        lines: impl IntoIterator<Item = OnlineLine<'a>>,
        f: &VaultFilter,
    ) -> Vec<VaultLine> {
        let needle = f.search.to_lowercase();
        let items = self.items();
        let mut out: Vec<VaultLine> = lines
            .into_iter()
            .filter(|&(_, fluid, ..)| if fluid { f.fluids } else { f.items })
            .filter_map(|(key, fluid, count, craftable)| {
                let (id, name) = if fluid {
                    let id: u32 = key.parse().ok()?;
                    (id, format!("#{id}"))
                } else {
                    let id = items.id(key)?;
                    (id.0, crate::i18n::item_def_name(items.get(id)))
                };
                (name.to_lowercase().contains(&needle) || key.contains(&needle)).then_some(
                    VaultLine {
                        key: id,
                        fluid,
                        name,
                        count,
                        craftable,
                    },
                )
            })
            .collect();
        out.sort_by(|a, b| match f.by_count {
            true => a.count.cmp(&b.count).then(a.key.cmp(&b.key)),
            false => a.name.cmp(&b.name).then(a.key.cmp(&b.key)),
        });
        if f.descending {
            out.reverse();
        }
        out
    }

    /// 这个方块在联机局里右键是否向服务端要库网窗口（终端、盘架、机柜）。
    pub(crate) fn online_terminal_at(&self, id: mw_world::BlockId) -> bool {
        // 机柜按朝向有几个方块状态，认第一个。
        let id = self.registry().state(id).map_or(id, |s| s.first);
        [
            "base:rack_cabinet",
            "base:vault_term",
            "base:vault_term_craft",
            "base:vault_term_card",
            "base:vault_term_feed",
            "base:vault_rack",
        ]
        .iter()
        .any(|name| self.registry().lookup(name) == Some(id))
    }
}
