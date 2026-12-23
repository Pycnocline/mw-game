//! 方块的破坏规格：硬度、工具门槛、掉落表与容器种类。

use mw_world::{BlockId, BlockRegistry, HarvestReq, StateKind, ToolKind, UNBREAKABLE};

/// 方块自带的容器种类，决定拆除前要先清空哪类存储。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContainerKind {
    /// 箱子（含铜箱、铁箱和工程仓）。
    Chest,
    /// 底座燃料熔炉：四个槽加燃烧状态，拆除时槽内物品转入背包。
    Furnace,
}

/// 破坏一个方块所需的全部静态信息，纯数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakSpec {
    /// 方块稳定名称。
    pub name: String,
    /// 徒手挖掘毫秒数，`0` 为瞬间，[`UNBREAKABLE`] 为不可破坏。
    pub hardness_ms: u32,
    /// 需要的工具种类，`None` 为无门槛。
    pub tool: Option<ToolKind>,
    /// 需要的最低工具档位，无门槛时为 0。
    pub min_tier: u8,
    /// 掉落表：`(物品名, 数量)`，没有对应物品的方块为空。
    pub drops: Vec<(String, u32)>,
    /// 方块若自带容器，给出种类。
    pub container: Option<ContainerKind>,
}

impl BreakSpec {
    /// 是否允许破坏。
    pub fn breakable(&self) -> bool {
        self.hardness_ms != UNBREAKABLE
    }

    /// 采集掉落门槛；无门槛（含 `min_tier == 0` 的顺手工具）返回 `None`。
    pub fn harvest_req(&self) -> Option<HarvestReq> {
        self.tool
            .filter(|_| self.min_tier > 0)
            .map(|kind| HarvestReq {
                kind,
                min_tier: self.min_tier,
            })
    }
}

fn doubled(def: &mw_world::BlockDef) -> bool {
    def.state
        .is_some_and(|s| s.kind == StateKind::Slab && s.index == 2)
}

/// 由方块注册表生成破坏规格。
///
/// `drop_item` 按方块名给出掉落物品名，通常是
/// `|b| mw_sandbox::mapping::drop_for_block(&items, b)`，本包不依赖物品表。
/// 未登记的编号返回 `None`。
pub fn break_spec_from(
    blocks: &dyn BlockRegistry,
    id: BlockId,
    drop_item: impl Fn(&str) -> Option<String>,
) -> Option<BreakSpec> {
    let def = blocks.def(id)?;
    let (tool, min_tier) = def
        .harvest
        .filter(|h| h.min_tier > 0)
        .map_or((None, 0), |h| (Some(h.kind), h.min_tier));
    let container = match def.name.strip_prefix("base:") {
        Some("furnace") => Some(ContainerKind::Furnace),
        Some("work_depot") => Some(ContainerKind::Chest),
        Some(rest) => rest
            .strip_prefix("chest")
            .filter(|r| r.is_empty() || r.starts_with('_'))
            .map(|_| ContainerKind::Chest),
        None => None,
    };
    Some(BreakSpec {
        name: def.name.clone(),
        hardness_ms: def.break_ms,
        tool,
        min_tier,
        drops: if mw_sandbox::mapping::is_no_drop(&def.name) {
            Vec::new()
        } else {
            drop_item(&def.name)
                // 叠成整格的半砖拆掉还是两块。
                .map(|item| (item, if doubled(def) { 2 } else { 1 }))
                .into_iter()
                .collect()
        },
        container,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Registry};

    #[test]
    fn explicit_no_drop_clears_drops_even_with_fallback_closure() {
        let mut reg = Registry::new();
        let snow_layer = reg
            .register(BlockDef::solid(mw_world::SNOW_LAYER, 1))
            .unwrap();
        let dirt = reg
            .register(BlockDef {
                harvest: Some(HarvestReq {
                    kind: ToolKind::Shovel,
                    min_tier: 0,
                }),
                ..BlockDef::solid("base:dirt", 2)
            })
            .unwrap();
        let stone = reg
            .register(BlockDef {
                harvest: Some(HarvestReq {
                    kind: ToolKind::Pickaxe,
                    min_tier: 1,
                }),
                ..BlockDef::solid("base:stone", 3)
            })
            .unwrap();
        let fallback = |name: &str| Some(name.to_owned());
        assert!(break_spec_from(&reg, snow_layer, fallback)
            .unwrap()
            .drops
            .is_empty());
        let dirt_spec = break_spec_from(&reg, dirt, fallback).unwrap();
        assert_eq!(dirt_spec.harvest_req(), None);
        assert_eq!(dirt_spec.drops, vec![("base:dirt".into(), 1)]);
        let stone_spec = break_spec_from(&reg, stone, fallback).unwrap();
        assert_eq!(
            stone_spec.harvest_req(),
            Some(HarvestReq {
                kind: ToolKind::Pickaxe,
                min_tier: 1,
            })
        );
    }
}
