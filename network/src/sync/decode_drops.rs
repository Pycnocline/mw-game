//! 场景掉落物投影类型、物品名解析与载荷重映射辅助。

use super::{wire, Entity, View};
use anyhow::Result;
use mw_wire::{
    decode_drop_any, remap_drop_payload, DecodedDrop, ItemRemap, ItemTable, DROP_DEFAULT_DIM,
    DROP_DEFAULT_FRAME, DROP_ENTITY_KIND,
};

/// 已校验的地面物品。物品以稳定键传给应用层，并保留所属空间、参考系、局部坐标与采样时刻。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneDrop {
    /// 掉落物编号。
    pub id: u64,
    /// 外层世界毫米坐标（用于兴趣区块与可见性）。
    pub pos_mm: [i32; 3],
    /// 所属参考系内的局部毫米坐标（普通世界等于 `pos_mm`）。
    pub local_pos_mm: [i32; 3],
    /// 所属维度标识（例如 `"base:overworld"`）。
    pub dim: String,
    /// 所属附着空间编号（`None` 为普通世界）。
    pub space_id: Option<u32>,
    /// 所属参考系标识（例如 `"base:world"` 或 `"space:7"`）。
    pub frame: String,
    /// 权威采样时刻（游戏毫秒）。
    pub time_ms: u64,
    /// 单调递增版本号。
    pub version: u64,
    /// 物品键。
    pub item: String,
    /// 数量。
    pub count: u32,
}

impl View {
    /// 当前场景中与地形同版的地面物品。
    pub fn drops(&self) -> impl Iterator<Item = SceneDrop> + '_ {
        self.scene.entities.iter().filter_map(|(&id, entity)| {
            let item = self.drop_item_name(entity)?;
            let len = self
                .local_items
                .as_ref()
                .map_or(self.item_table.len(), |v| v.len() as u32);
            match decode_drop_any(&entity.data, len).ok()? {
                DecodedDrop::Legacy(data) => Some(SceneDrop {
                    id,
                    pos_mm: entity.pos,
                    local_pos_mm: entity.pos,
                    dim: DROP_DEFAULT_DIM.to_owned(),
                    space_id: None,
                    frame: DROP_DEFAULT_FRAME.to_owned(),
                    time_ms: 0,
                    version: self.scene.revision,
                    item: item.to_owned(),
                    count: data.count,
                }),
                DecodedDrop::Meta(meta) => Some(SceneDrop {
                    id,
                    pos_mm: entity.pos,
                    local_pos_mm: meta.local_pos_mm,
                    dim: meta.dim,
                    space_id: meta.space_id,
                    frame: meta.frame,
                    time_ms: meta.time_ms,
                    version: meta.version,
                    item: item.to_owned(),
                    count: meta.count,
                }),
            }
        })
    }

    /// 按当前视图解析掉落物实体的稳定物品名称；非掉落物或载荷非法时返回 `None`。
    pub fn drop_item_name(&self, entity: &Entity) -> Option<&str> {
        if entity.kind != DROP_ENTITY_KIND {
            return None;
        }
        let table_len = match &self.local_items {
            Some(local) => u32::try_from(local.len()).ok()?,
            None => self.item_table.len(),
        };
        let drop = decode_drop_any(&entity.data, table_len).ok()?;
        match &self.local_items {
            Some(local) => local.get(drop.item_slot() as usize).map(String::as_str),
            None => self.item_table.name(drop.item_slot()),
        }
    }
}

pub(super) fn remap_drop(
    kind: u16,
    data: Vec<u8>,
    item_table: &ItemTable,
    item_remap: Option<&ItemRemap>,
) -> Result<Vec<u8>> {
    if kind != DROP_ENTITY_KIND {
        return Ok(data);
    }
    if let Some(remap) = item_remap {
        wire(remap_drop_payload(&data, item_table.len(), |slot| {
            remap.apply(slot)
        }))
    } else {
        wire(decode_drop_any(&data, item_table.len()))?;
        Ok(data)
    }
}
