//! 权威服务与 `sync::Publication` 之间的快照转换与物品名称表辅助函数。

use crate::sync::{Entity, Publication, Scene};
use anyhow::{ensure, Context, Result};
use mw_mod_drops::DropsSnapshot;
use mw_wire::{encode_drop_payload, DropPayload, DROP_ENTITY_KIND};
use mw_world::{Chunk, ChunkPos, NameTable, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) fn build_items(explicit: &[String], snapshot: &DropsSnapshot) -> NameTable {
    if !explicit.is_empty() {
        return NameTable::from_names(explicit.to_vec());
    }
    let mut ids = BTreeSet::new();
    for d in &snapshot.drops {
        ids.insert(d.item);
    }
    NameTable::from_names(
        ids.into_iter()
            .map(|id| format!("base:legacy_item_{id}"))
            .collect(),
    )
}

pub(super) fn group_drops(
    snapshot: &DropsSnapshot,
    items: &NameTable,
    explicit: bool,
) -> Result<BTreeMap<ChunkPos, BTreeMap<u64, Entity>>> {
    let mut out = BTreeMap::<_, BTreeMap<_, _>>::new();
    for d in &snapshot.drops {
        let mm = d.pos.map(|p| (f64::from(p) * 1000.).floor());
        ensure!(
            mm.iter()
                .all(|&n| n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)),
            "drop outside scene range"
        );
        let pos = mm.map(|n| n as i32);
        let [x, y, z] = pos.map(|n| n.div_euclid(CHUNK_SIZE * 1000));
        let slot = if explicit {
            ensure!(
                (d.item as usize) < items.names().len(),
                "drop item {} missing from item table",
                d.item
            );
            d.item
        } else {
            let key = format!("base:legacy_item_{}", d.item);
            items
                .names()
                .iter()
                .position(|n| n == &key)
                .with_context(|| format!("missing legacy item {key}"))? as u32
        };
        let data = encode_drop_payload(DropPayload {
            item_slot: slot,
            count: d.count,
        })
        .to_vec();
        ensure!(
            out.entry(ChunkPos::new(x, y, z))
                .or_default()
                .insert(
                    d.id,
                    Entity {
                        kind: DROP_ENTITY_KIND,
                        pos,
                        data,
                    },
                )
                .is_none(),
            "duplicate drop"
        );
    }
    Ok(out)
}

pub(super) fn build_publications(
    positions: &BTreeSet<ChunkPos>,
    revision: u64,
    chunks: &BTreeMap<ChunkPos, Chunk>,
    drops: &DropsSnapshot,
    blocks: &Arc<NameTable>,
    items: &Arc<NameTable>,
    explicit_items: bool,
) -> Result<BTreeMap<ChunkPos, Publication>> {
    let mut by_chunk = group_drops(drops, items, explicit_items)?;
    let mut out = BTreeMap::new();
    for &pos in positions {
        let chunk = chunks
            .get(&pos)
            .with_context(|| format!("missing chunk {pos:?}"))?
            .clone();
        let scene = Scene {
            pos,
            revision,
            chunk,
            entities: by_chunk.remove(&pos).unwrap_or_default(),
        };
        out.insert(
            pos,
            Publication::new_with_items(scene, blocks.clone(), items.clone())?,
        );
    }
    Ok(out)
}
