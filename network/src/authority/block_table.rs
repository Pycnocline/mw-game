//! 宿主的方块规则表：存档只记名称与编号，破坏规格与实心与否按名称对齐到完整方块注册表。
//!
//! 完整注册表由地形调色板与基础方块、木门、床登记而成，只作名称到定义的查表来源；
//! 存档方块表里没有对应定义的名称（例如其他玩法包的方块）不可破坏，按实心处理。

use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_mod_terrain::{break_spec_from, BreakSpec};
use mw_world::state::Aabb;
use mw_world::{BlockId, BlockRegistry, Body, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::LazyLock;

static REFERENCE: LazyLock<Result<Registry, String>> = LazyLock::new(|| {
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg)?;
    mw_sandbox::blocks::register_basic_blocks(&mut reg)?;
    mw_sandbox::doors::register_door_blocks(&mut reg)?;
    mw_sandbox::bed::register_bed_block(&mut reg)?;
    mw_sandbox::charge::register_charge_blocks(&mut reg)?;
    mw_sandbox::hopper::register_hopper_blocks(&mut reg)?;
    mw_sandbox::crafter::register_crafter_block(&mut reg)?;
    mw_sandbox::construction::register_construction_blocks(&mut reg)?;
    mw_sandbox::rail::register_rail_blocks(&mut reg)?;
    mw_circuit::register_blocks(&mut reg)?;
    mw_sandbox::campfire::register_campfire_blocks(&mut reg)?;
    mw_sandbox::casting_bed::register_casting_blocks(&mut reg)?;
    // 手动弃置点有独立伴随域，方块本身按普通实心方块挖掘并掉落。
    use mw_mod_containers::disposal::{BIN_BLOCK, SINK_BLOCK};
    for name in [BIN_BLOCK, SINK_BLOCK] {
        reg.register(mw_world::BlockDef::solid(name, 1))?;
    }
    mw_packs::vehicle::register_blocks(&mut reg)?;
    mw_packs::register_frequency_chest(&mut reg)?;
    mw_packs::register_drawer_blocks(&mut reg)?;
    mw_packs::register_machine_bodies(&mut reg)?;
    mw_packs::command_post::register_block(&mut reg)?;
    Ok(reg)
});

/// 名称到完整定义的参考注册表，物理按它给出下落、流体与需支撑属性。
pub(super) fn reference() -> Result<&'static Registry> {
    REFERENCE
        .as_ref()
        .map_err(|e| anyhow!("block reference registry: {e}"))
}

/// 权威端没有登记外形的方块（工业、库网）按名字给遮挡盒。线缆和管道只算核心（资源包最细的
/// 核心是 10..22，再收 1/32 余量），连接臂不挡；太阳能板是薄板；其余按整格。
fn unregistered_sight(name: &str) -> Aabb {
    let short = name.strip_prefix("base:").unwrap_or(name);
    // 去掉末尾的等级后缀再整名比对：`cable_junction` 这类整格方块不能算进来。
    let family = match short.rsplit_once("_t") {
        Some((head, tier)) if tier.parse::<u8>().is_ok() => head,
        _ => short,
    };
    let conduit = [
        "wire",
        "cable",
        "control_cable",
        "pipe",
        "fluid_pipe",
        "pipe_sealed",
        "pipe_wide",
        "pipe_wide_sealed",
        "pipe_extractor",
        "pipe_filter",
        "pipe_fork",
        "pipe_limiter",
        "pipe_sorter",
        "vault_line_light",
        "vault_line_trunk",
    ]
    .contains(&family)
        || ["vault_line_light_", "vault_line_trunk_"]
            .iter()
            .any(|p| short.starts_with(p));
    if conduit {
        Aabb::new([11; 3], [21; 3])
    } else if short == "solar_panel_t1" {
        Aabb::new([0; 3], [32, 5, 32])
    } else {
        Aabb::FULL
    }
}

/// 染色的库网线缆不是单独的物品，掉落按没染色的名字查。
fn undyed(name: &str) -> &str {
    let base = ["vault_line_light", "vault_line_trunk"];
    base.iter()
        .find_map(|b| {
            let at = name.find(b)? + b.len();
            name[at..].starts_with('_').then(|| &name[..at])
        })
        .unwrap_or(name)
}

/// 按编号索引的规则表。
pub(super) struct BlockTable {
    ids: BTreeMap<String, BlockId>,
    names: Vec<String>,
    specs: Vec<Option<BreakSpec>>,
    solid: Vec<bool>,
    boxes: Vec<Vec<Aabb>>,
    sight: Vec<Vec<Aabb>>,
    submerged: Vec<Option<BlockId>>,
    bodies: Vec<Option<Body>>,
}

impl BlockTable {
    /// `names` 是存档方块表（下标即编号，0 为空气），`items` 决定破坏掉落的物品名。
    pub(super) fn build(names: &[String], items: &ItemRegistry) -> Result<Self> {
        let reference = REFERENCE
            .as_ref()
            .map_err(|e| anyhow!("block reference registry: {e}"))?;
        let mut table = Self {
            ids: BTreeMap::new(),
            names: names.to_vec(),
            specs: Vec::with_capacity(names.len()),
            solid: Vec::with_capacity(names.len()),
            boxes: Vec::with_capacity(names.len()),
            sight: Vec::with_capacity(names.len()),
            submerged: Vec::new(),
            bodies: Vec::with_capacity(names.len()),
        };
        for (i, name) in names.iter().enumerate() {
            table.ids.entry(name.clone()).or_insert(BlockId(i as u32));
            let known = reference.lookup(name);
            let spec = known.and_then(|id| {
                break_spec_from(reference, id, |b| {
                    mw_sandbox::mapping::drop_for_block(items, undyed(b))
                })
            });
            table.specs.push(spec);
            table
                .bodies
                .push(known.and_then(|id| reference.body(id).cloned()));
            let small = mw_mod_blocks::is_small(name);
            let door = mw_mod_blocks::door_boxes(name);
            table.sight.push(match known {
                _ if door.is_some() => door.clone().unwrap_or_default(),
                _ if i == AIR.0 as usize || small => Vec::new(),
                Some(id) => mw_world::sight_boxes(reference, id),
                None => vec![unregistered_sight(name)],
            });
            table.solid.push(
                i != AIR.0 as usize && !small && known.is_none_or(|id| reference.is_solid(id)),
            );
            let boxes = match known {
                _ if door.is_some() => door.unwrap_or_default(),
                _ if i == AIR.0 as usize => Vec::new(),
                Some(id) if reference.is_solid(id) => reference.collision_boxes(id).to_vec(),
                Some(_) => Vec::new(),
                None => vec![Aabb::FULL],
            };
            // 栅栏与关着的栅栏门高一格半，跳不过去；规则同单机（`mw_world::walk`）。
            table.boxes.push(if mw_world::walk::is_barrier(name) {
                boxes
                    .into_iter()
                    .map(mw_world::walk::raise_barrier)
                    .collect()
            } else {
                boxes
            });
        }
        // 水方块可能排在含水方块后面，名称表收齐后再对编号。
        table.submerged = names
            .iter()
            .map(|name| {
                let water = reference.submerged_in(reference.lookup(name)?)?;
                table.ids.get(&reference.def(water)?.name).copied()
            })
            .collect();
        Ok(table)
    }

    pub(super) fn body(&self, block: BlockId) -> Option<Body> {
        self.bodies.get(block.0 as usize).cloned().flatten()
    }

    pub(super) fn submerged_in(&self, block: BlockId) -> Option<BlockId> {
        self.submerged.get(block.0 as usize).copied().flatten()
    }

    /// 用宿主已知的规则覆盖某个名称的破坏规格与实心属性，名称不在存档方块表里则忽略。
    #[cfg_attr(not(any(feature = "farm", feature = "husbandry")), allow(dead_code))]
    pub(super) fn override_block(&mut self, name: &str, spec: BreakSpec, solid: bool) {
        if let Some(id) = self.ids.get(name).copied() {
            self.specs[id.0 as usize] = Some(spec);
            self.solid[id.0 as usize] = solid;
            self.boxes[id.0 as usize] = if solid { vec![Aabb::FULL] } else { Vec::new() };
        }
    }

    pub(super) fn name(&self, block: BlockId) -> Option<&str> {
        self.names.get(block.0 as usize).map(String::as_str)
    }

    pub(super) fn id(&self, name: &str) -> Option<BlockId> {
        self.ids.get(name).copied()
    }

    /// 手持方块 `block` 按命中面与放置环境编码选出的状态族变体，规则同单机（`mw_world::placed_variant`）。
    /// 变体按名称对回存档方块表；存档里没有这个变体、或编码不合法时返回 `None`，整条放置被拒。
    /// 不属于状态族的方块、或编码为 [`mw_world::LOOK_NONE`] 时原样返回。
    pub(super) fn placed(&self, block: BlockId, face: u8, look: u8) -> Option<BlockId> {
        if look == mw_world::LOOK_NONE {
            return Some(block);
        }
        let reference = reference().ok()?;
        let name = self.names.get(block.0 as usize)?;
        let known = reference.lookup(name);
        let state = known.and_then(|id| reference.state(id));
        let picked = mw_world::placed_variant(state, known.unwrap_or(block), face, look)?;
        if state.is_none() {
            return Some(block);
        }
        self.ids.get(&reference.def(picked)?.name).copied()
    }

    /// 半砖叠整格，规则同单机；编号按名称对回存档方块表。
    pub(super) fn stacked(&self, under: BlockId, face: u8, block: BlockId) -> Option<BlockId> {
        let reference = reference().ok()?;
        let known = |id: BlockId| reference.lookup(self.names.get(id.0 as usize)?);
        let face = *mw_world::Face::ALL.get(usize::from(face))?;
        let full = mw_world::merge_slab(reference, known(under)?, face, known(block)?)?;
        self.ids.get(&reference.def(full)?.name).copied()
    }

    pub(super) fn spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.specs.get(block.0 as usize)?.clone()
    }

    /// 阻挡身体的盒子，单位 1/32 格；空气、水、草、火把与打开的门没有盒子。
    pub(super) fn collision_boxes(&self, block: BlockId) -> &[Aabb] {
        self.boxes.get(block.0 as usize).map_or(&[], Vec::as_slice)
    }

    /// 挡视线的盒子。
    pub(super) fn sight_boxes(&self, block: BlockId) -> &[Aabb] {
        self.sight.get(block.0 as usize).map_or(&[], Vec::as_slice)
    }

    /// 身体能否站进这一格：空气，以及开着的门帘、导线、门铃与实用薄板（贴边或贴地的薄件）。
    pub(super) fn passable(&self, block: BlockId) -> bool {
        block == AIR
            || self
                .names
                .get(block.0 as usize)
                .is_some_and(|n| mw_mod_blocks::passable(n))
    }

    pub(super) fn is_solid(&self, block: BlockId) -> bool {
        self.solid.get(block.0 as usize).copied().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_by_name_and_treats_unknown_blocks_as_solid_and_unbreakable() {
        let items = mw_sandbox::builtin().unwrap().0;
        let names: Vec<String> = ["base:air", "base:stone", "base:sand", "mod:strange"]
            .map(String::from)
            .into();
        let t = BlockTable::build(&names, &items).unwrap();
        assert_eq!(t.id("base:sand"), Some(BlockId(2)));
        assert!(!t.is_solid(BlockId(0)) && t.is_solid(BlockId(1)) && t.is_solid(BlockId(3)));
        let stone = t.spec(BlockId(1)).unwrap();
        assert_eq!(stone.drops, vec![("cobble".to_owned(), 1)]);
        assert!(stone.tool.is_some(), "stone needs a pickaxe");
        assert!(t.spec(BlockId(2)).unwrap().tool.is_none());
        assert!(t.spec(BlockId(3)).is_none());
    }
}

#[cfg(test)]
mod sight_tests {
    use super::*;

    /// 名字规则与默认资源包的连接件逐一对上，且遮挡核心不超过任何一个模型核心。
    #[test]
    fn conduit_rule_matches_the_default_pack() {
        let text = include_str!("../../../assets/packs/default/blocks.json");
        let pack: serde_json::Value = serde_json::from_str(text).unwrap();
        let core = Aabb::new([11; 3], [21; 3]);
        for (name, block) in pack["blocks"].as_object().unwrap() {
            let connector = block["model"] == "connector";
            assert_eq!(unregistered_sight(name) == core, connector, "{name}");
            if connector {
                let p = &block["parts"]["params"];
                assert!(p["lo"].as_u64().unwrap() * 2 < 11, "{name}");
                assert!(p["hi"].as_u64().unwrap() * 2 > 21, "{name}");
            }
        }
    }
}

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod door_tests;
