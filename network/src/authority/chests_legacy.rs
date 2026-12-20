//! 旧版 `chests` 数字槽（v1、v2）的编号还原：冻结的历史物品表，只用于迁移。
//!
//! 旧槽只存运行期物品编号。编号含义取决于存档当时的玩法包组合，所以按设计
//! `docs/design/foundation/container-item-data.md` 第 3 节还原：前 12 项在所有组合里一致，直接映射；
//! 之后按世界配置记录（`profile`）重建原表，记录缺失、与实际装配冲突或候选表对该编号的解释不一致时拒绝。
//! 表文件 `chests_legacy/catalog.txt` 与单机侧冻结表内容相同；两处各自只读，改动须同步。
use mw_items::{ItemId, ItemRegistry};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_save::WorldMeta;

const TABLE: &str = include_str!("chests_legacy/catalog.txt");
/// 各历史组合从 0 起一致的前缀长度。
const PREFIX: usize = 12;
const PACKS: [&str; 5] = ["factory", "vault", "farm", "husbandry", "combat"];

fn table(mask: usize, door: bool) -> Vec<&'static str> {
    TABLE
        .lines()
        .flat_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let pack = fields.next().unwrap_or_default();
            let enabled = pack == "base"
                || PACKS
                    .iter()
                    .position(|&s| s == pack)
                    .is_some_and(|i| mask & (1 << i) != 0);
            fields.filter(move |key| enabled && (door || !matches!(*key, "wooden_door" | "bed")))
        })
        .collect()
}

/// 按存档原配置还原旧编号。候选表在第一次需要前缀之外的编号时才建。
pub(super) struct Legacy<'a> {
    meta: &'a WorldMeta,
    candidates: Vec<Vec<&'static str>>,
}

impl<'a> Legacy<'a> {
    /// `meta` 须是存盘原样的世界元数据，不能是补过名称的副本。
    pub(super) fn new(meta: &'a WorldMeta) -> Self {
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
        let has = |s: &str| self.meta.names.names().iter().any(|n| n == s);
        let explicit = record
            .split_ascii_whitespace()
            .any(|s| s.starts_with("packs="));
        // 旧版空 packs 可能没反映实际装配：从方块名判断是否有可能是更大的组合。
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

    /// 旧编号对应的当前物品。表不唯一、编号越界或当前表没有该物品都报错。
    pub(super) fn resolve(&mut self, id: u32, items: &ItemRegistry) -> Result<ItemId, String> {
        let idx = id as usize;
        let key = if idx < PREFIX {
            TABLE
                .lines()
                .flat_map(|l| l.split_whitespace().skip(1))
                .nth(idx)
                .ok_or("冻结表缺项")?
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
