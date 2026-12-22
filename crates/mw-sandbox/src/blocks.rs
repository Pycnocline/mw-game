//! 沙盒基础方块。建材和家具可以分段登记，让装配方保持已有世界的编号顺序。

use mw_world::{BlockId, HarvestReq, Registry, StateKind, TextureLayout, ToolKind};

enum Look {
    Cube,
    /// 立方体，和天然岩石一样要镐才掉东西。
    Rock,
    Glass,
    Mounted,
    Capped,
    Faced,
}

struct Entry(&'static [&'static str], Look, Option<(u8, [u8; 3])>);

/// 可独立登记的一组基础方块。名称、光照和登记结果来自同一张表。
pub struct BasicGroup(&'static [Entry]);

/// 建材和五种安装方向的火把。
pub const BUILDING: BasicGroup = BasicGroup(&[
    Entry(&["base:planks"], Look::Cube, None),
    Entry(&["base:panel"], Look::Cube, None),
    Entry(&["base:glass"], Look::Glass, None),
    Entry(
        &[
            "base:torch_north",
            "base:torch_east",
            "base:torch_south",
            "base:torch_west",
            "base:torch_floor",
        ],
        Look::Mounted,
        Some((14, [0xff, 0xb2, 0x5a])),
    ),
]);

/// 工作台、熔炉、普通箱子和储块。
pub const FURNITURE: BasicGroup = BasicGroup(&[
    Entry(&["base:workbench"], Look::Capped, None),
    Entry(
        &["base:furnace"],
        Look::Faced,
        Some((8, [0xff, 0x9a, 0x4a])),
    ),
    Entry(&["base:chest"], Look::Faced, None),
    // 储块：9 个同种材料压成一块，可原样拆回。
    Entry(&["base:copper_block"], Look::Cube, None),
    Entry(&["base:iron_block"], Look::Cube, None),
    Entry(&["base:coal_block"], Look::Cube, None),
    // 岩石挖下来的碎石，可原样放回；要变回岩石得进熔炉。
    Entry(&["base:cobble"], Look::Rock, None),
]);

impl BasicGroup {
    /// 按登记顺序列出所有名称，包含每个安装方向。
    pub fn names(&self) -> impl Iterator<Item = String> {
        self.0
            .iter()
            .flat_map(|entry| entry.0.iter().copied())
            .map(String::from)
    }

    /// 发光方块的名称、亮度和颜色。
    pub fn glow(&self) -> impl Iterator<Item = (String, u8, [u8; 3])> {
        self.0.iter().flat_map(|Entry(names, _, light)| {
            names.iter().filter_map(move |&name| {
                light.map(|(level, color)| (name.to_owned(), level, color))
            })
        })
    }

    /// 从已有方块占用的最高纹理槽之后开始登记，重名时返回错误。
    pub fn register(&self, reg: &mut Registry) -> Result<Vec<BlockId>, String> {
        let mut slots = reg.texture_slots();
        let mut ids = Vec::new();
        for Entry(names, look, light) in self.0 {
            let layout = match look {
                Look::Capped => TextureLayout::Capped,
                Look::Faced => TextureLayout::Faced,
                _ => TextureLayout::Cube,
            };
            let mut def = slots.solid(names[0], layout)?;
            if let Some((level, color)) = *light {
                (def.emission, def.emission_color) = (level, color);
            }
            if names[0] == "base:planks" {
                def.harvest = Some(HarvestReq {
                    kind: ToolKind::Axe,
                    min_tier: 0,
                });
            }
            match look {
                Look::Cube => {}
                Look::Rock => {
                    def.break_ms = 1500;
                    def.harvest = Some(HarvestReq {
                        kind: ToolKind::Pickaxe,
                        min_tier: 1,
                    });
                }
                Look::Glass => def.opaque = false,
                Look::Mounted => {
                    def.solid = false;
                    def.opaque = false;
                    def.needs_support = true;
                }
                Look::Capped | Look::Faced => def.usable = true,
            }
            if matches!(look, Look::Mounted) {
                let first = reg.register_stateful(def, StateKind::Mounted)?;
                ids.extend(
                    (0..StateKind::Mounted.variants()).map(|i| BlockId(first.0 + u32::from(i))),
                );
            } else {
                ids.push(reg.register(def)?);
            }
        }
        Ok(ids)
    }
}

/// 在地形之后依次登记基础建材和家具，返回全部新增编号。
pub fn register_basic_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut ids = BUILDING.register(reg)?;
    ids.extend(FURNITURE.register(reg)?);
    Ok(ids)
}
