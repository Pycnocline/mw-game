//! 随档保存的物品键表。读档时按它分配编号，见 [`mw_items::Catalog::build_ordered`]。

use super::Saving;
use mw_items::ItemRegistry;
use mw_save::StateStore;

/// 记录所在的状态域，只写在主维度：各维度共用一张物品表。
const DOMAIN: &str = "host-item-order";

impl Saving {
    /// 存档里记的物品顺序；没记过时为空。读不出时报错，不拿默认顺序顶上。
    pub(crate) fn item_order(&self) -> Result<Vec<String>, String> {
        let bytes = self
            .source
            .with_store(|s| s.read_state(DOMAIN))
            .map_err(|e| format!("物品顺序：{e}"))?;
        let Some(bytes) = bytes else {
            return Ok(Vec::new());
        };
        let text = String::from_utf8(bytes).map_err(|_| "物品顺序不是文本")?;
        Ok(text.lines().map(str::to_owned).collect())
    }
}

/// 写下 `items` 当前的顺序。`store` 须是主维度的。
pub(crate) fn write(store: &mut dyn StateStore, items: &ItemRegistry) -> Result<(), String> {
    let keys: Vec<&str> = items.ids().map(|id| items.get(id).key.as_str()).collect();
    store
        .write_state(DOMAIN, keys.join("\n").as_bytes())
        .map_err(|e| format!("{DOMAIN}：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::VoxelGame;
    use mw_save::{ChunkStore, DirStore};
    use mw_stream::StreamConfig;

    fn open(dir: &std::path::Path) -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        VoxelGame::open(Some(dir.to_path_buf()), 5, cfg).expect("open")
    }

    /// 模拟旧版本写的档：那时表里少一样排在前面的物品。换版本后旧编号不动。
    #[test]
    fn an_older_item_order_keeps_every_id_after_reopening() {
        let dir = std::env::temp_dir().join(format!("mw-item-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut g = open(&dir);
        let now: Vec<String> = g
            .items()
            .ids()
            .map(|id| g.items().get(id).key.clone())
            .collect();
        let mut older = now.clone();
        let added = older.remove(10);
        g.save().unwrap();
        let registry = g.registry.clone();
        drop(g);
        let mut store = DirStore::open(&dir, registry.as_ref()).unwrap();
        store
            .write_state(DOMAIN, older.join("\n").as_bytes())
            .unwrap();
        ChunkStore::flush(&mut store).unwrap();
        drop(store);

        let mut g = open(&dir);
        eprintln!(
            "order len {} older {}",
            g.saving.as_ref().unwrap().item_order().unwrap().len(),
            older.len()
        );
        let last = older.len();
        assert_eq!(g.items().id(&now[11]).map(|i| i.0), Some(10));
        assert_eq!(g.items().id(&added).map(|i| i.0), Some(last as u32));
        g.dim_command("far").expect("换到远外域");
        assert_eq!(g.items().id(&added).map(|i| i.0), Some(last as u32));
        drop(g);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
