//! 把实体变化应用到场景，并校验、重映射掉落物载荷。
use super::decode_drops::remap_drop;
use super::{Entity, Scene};
use anyhow::{ensure, Context, Result};
use mw_wire::{EntityOp, ItemTable};

/// 逐条应用。任何一条对不上当前场景都报错，由调用方丢弃整个场景。
pub(super) fn apply(
    scene: &mut Scene,
    ops: Vec<EntityOp>,
    items: &ItemTable,
    local_items: Option<&[String]>,
) -> Result<()> {
    let item_remap = local_items.map(|names| items.remap_to(names));
    for op in ops {
        match op {
            EntityOp::Spawn {
                id,
                kind,
                pos,
                data,
            } => {
                let data = remap_drop(kind, data, items, item_remap.as_ref())?;
                ensure!(
                    scene
                        .entities
                        .insert(id, Entity { kind, pos, data })
                        .is_none(),
                    "duplicate spawn"
                );
            }
            EntityOp::Move { id, pos } => {
                scene.entities.get_mut(&id).context("unknown mover")?.pos = pos
            }
            EntityOp::Data { id, data } => {
                let entity = scene.entities.get_mut(&id).context("unknown entity")?;
                entity.data = remap_drop(entity.kind, data, items, item_remap.as_ref())?;
            }
            EntityOp::Despawn { id } => {
                scene.entities.remove(&id).context("unknown despawn")?;
            }
        }
    }
    Ok(())
}
