//! 只用于 v1/v2 数字槽。冻结旧登记结果，增删当前物品不会改变旧编号的含义。
//! catalog.txt 前 356 项来自旧版默认表加门、床，按分段插入后的次序分组；末尾是三个可选包。
use mw_items::{ItemId, ItemRegistry};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_save::WorldMeta;

const TABLE: &str = include_str!("container_legacy/catalog.txt");
const PREFIX: usize = 12;
const PACKS: [&str; 5] = ["factory", "vault", "farm", "husbandry", "combat"];

fn table(mask: usize, door: bool) -> Vec<&'static str> {
    TABLE
        .lines()
        .flat_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let pack = fields.next().unwrap();
            let enabled = pack == "base"
                || PACKS
                    .iter()
                    .position(|&s| s == pack)
                    .is_some_and(|i| mask & (1 << i) != 0);
            fields.filter(move |key| enabled && (door || !matches!(*key, "wooden_door" | "bed")))
        })
        .collect()
}

pub(crate) struct Legacy<'a> {
    meta: &'a WorldMeta,
    candidates: Vec<Vec<&'static str>>,
}

impl<'a> Legacy<'a> {
    pub fn new(meta: &'a WorldMeta) -> Self {
        Self {
            meta,
            candidates: Vec::new(),
        }
    }

    fn prepare(&mut self) -> Result<(), String> {
        let record = self
            .meta
            .records
            .get(RECORD_KEY)
            .ok_or("缺少 profile，请核对原玩法包组合并恢复配置后重试")?;
        let profile = WorldProfile::decode(record)?;
        let mut mask = 0;
        for name in &profile.packs {
            let key = name.strip_prefix("base:pack_").unwrap_or(name);
            let i = PACKS
                .iter()
                .position(|&p| p == key)
                .ok_or_else(|| format!("未知原玩法包 {name}，请恢复原物品表"))?;
            mask |= 1 << i;
        }
        if mask & 3 == 2 {
            return Err("旧配置的库网缺少工厂包".into());
        }
        // 读取原始名称表，不用当前构建补过名称的 DirStore::meta()。
        let has = |s: &str| self.meta.names.names().iter().any(|n| n == s);
        let explicit = record
            .split_ascii_whitespace()
            .any(|s| s.starts_with("packs="));
        let ambiguous = !explicit
            || (mask == 0
                && (!has("base:chest")
                    || has("base:chest_iron")
                    || has("base:warehouse")
                    || has("base:farmland")
                    || has("base:trough")));
        let doors = has(mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED);
        for m in 0..32 {
            if m & 3 == 2 || (!ambiguous && m != mask) {
                continue;
            }
            if doors || !has("base:chest") {
                self.candidates.push(table(m, true));
            }
            if !doors {
                self.candidates.push(table(m, false));
            }
        }
        Ok(())
    }

    pub fn resolve(&mut self, id: u32, items: &ItemRegistry) -> Result<ItemId, String> {
        let idx = id as usize;
        let key = if idx < PREFIX {
            TABLE
                .lines()
                .flat_map(|l| l.split_whitespace().skip(1))
                .nth(idx)
                .unwrap()
        } else {
            if self.candidates.is_empty() {
                self.prepare()?;
            }
            let mut keys = self.candidates.iter().map(|t| t.get(idx).copied());
            let first = keys.next().flatten();
            if let Some(second) = keys.find(|&k| k != first) {
                return Err(format!(
                    "原表不唯一（{first:?} / {second:?}），请核对原玩法包组合与表版本后重试"
                ));
            }
            first.ok_or("编号超出原物品表")?
        };
        items.id(key).ok_or_else(|| format!("当前表缺少物品 {key}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(
        feature = "factory",
        feature = "vault",
        feature = "farm",
        feature = "husbandry",
        feature = "combat"
    ))]
    #[test]
    fn frozen_order_matches_all_24_builtin_combinations() {
        let (content, _) = mw_content::default_items().unwrap();
        for mask in 0..32 {
            if mask & 3 == 2 {
                continue;
            }
            let mut packs = Vec::new();
            let ids = crate::pack::PackConfig::from_flags(
                mask & 1 != 0,
                mask & 2 != 0,
                mask & 4 != 0,
                mask & 8 != 0,
                mask & 16 != 0,
            )
            .enabled_ids();
            crate::packs::append_builtin_packs(&mut packs, &ids);
            let (items, _) =
                crate::registry_setup::build_catalog(mask & 1 != 0, mask & 2 != 0, &packs, &[])
                    .unwrap();
            // 旧表里的每一件都在，先后次序不变。之后加的物品插在哪里、有多少都可以。
            let frozen = table(mask, true);
            let old: std::collections::BTreeSet<_> = frozen.iter().copied().collect();
            let keys: Vec<_> = items
                .ids()
                .map(|id| items.get(id).key.as_str())
                .filter(|k| old.contains(k))
                .collect();
            assert_eq!(frozen, keys, "组合 {mask}");
            // 关掉的包不会漏进来：别的包的旧物品不在表里。骨头这类内容包也登记的，随工厂包进来。
            let foreign: Vec<_> = table(31, true)
                .into_iter()
                .filter(|k| !old.contains(k) && items.id(k).is_some())
                .filter(|k| mask & 1 == 0 || content.id(k).is_none())
                .collect();
            assert!(foreign.is_empty(), "组合 {mask} 多出 {foreign:?}");
            // 工厂和库网都开时，内容包的物品一件不少。
            let lost = content
                .ids()
                .map(|id| content.get(id).key.as_str())
                .find(|k| items.id(k).is_none());
            if mask & 3 == 3 {
                assert_eq!(lost, None, "组合 {mask}");
            }
            assert_eq!(items.id("freq_chest").is_some(), mask & 1 != 0);
        }
    }

    #[test]
    fn both_historical_tables_have_the_same_prefix() {
        for mask in 0..32 {
            if mask & 3 != 2 {
                assert_eq!(&table(mask, false)[..PREFIX], &table(0, true)[..PREFIX]);
            }
        }
        assert_eq!(table(0, true)[12], "glass");
        assert_eq!(table(3, true)[12], "wire");
        assert_eq!(table(3, true)[175], "wooden_door");
        assert_eq!(table(3, false)[175], "cable_t0");
    }

    #[cfg(feature = "vault")]
    #[test]
    fn use_original_catalog_and_reject_unresolved_empty_record() {
        let (items, _) = crate::default_items().unwrap();
        let mut meta = WorldMeta::default();
        meta.records
            .insert(RECORD_KEY.into(), "base:stable packs=factory,vault".into());
        meta.names =
            mw_world::NameTable::from_names(vec!["base:chest".into(), "base:chest_iron".into()]);
        let mut old = Legacy::new(&meta);
        assert_eq!(old.resolve(12, &items).unwrap(), items.id("wire").unwrap());
        assert_eq!(
            old.resolve(175, &items).unwrap(),
            items.id("cable_t0").unwrap()
        );
        meta.names = mw_world::NameTable::from_names(vec![
            "base:chest_iron".into(),
            mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED.into(),
        ]);
        assert_eq!(
            Legacy::new(&meta).resolve(175, &items).unwrap(),
            items.id("wooden_door").unwrap()
        );
        meta.records
            .insert(RECORD_KEY.into(), WorldProfile::stable().encode());
        assert!(Legacy::new(&meta).resolve(12, &items).is_err());
    }
}
