//! 权威服务与 `sync::Publication` 之间的快照转换与物品名称表辅助函数。

use super::decks::Decks;
use super::drop_space::{local_pos_mm, outer_pos_mm};
use crate::sync::{Entity, Publication, Scene};
use anyhow::{ensure, Context, Result};
use mw_mod_drops::DropsSnapshot;
use mw_wire::{encode_drop_meta, encode_drop_payload, DropMeta, DropPayload, DROP_ENTITY_KIND};
use mw_world::{Chunk, ChunkPos, NameTable, CHUNK_SIZE};
use mw_worldgen::water_tone::chunk_water_tones;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) type PublicationMap = BTreeMap<ChunkPos, Arc<Publication>>;
pub(super) type PublishedDrops = BTreeMap<ChunkPos, BTreeMap<u64, Entity>>;

pub(super) fn build_items(explicit: &[String], snapshot: Option<&DropsSnapshot>) -> NameTable {
    if !explicit.is_empty() {
        return NameTable::from_names(explicit.to_vec());
    }
    let mut ids = BTreeSet::new();
    if let Some(snapshot) = snapshot {
        for d in &snapshot.drops {
            ids.insert(d.item);
        }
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

pub(super) fn group_drops_in<F>(
    snapshot: &DropsSnapshot,
    items: &NameTable,
    explicit: bool,
    mut keep: F,
) -> Result<PublishedDrops>
where
    F: FnMut(&ChunkPos) -> bool,
{
    let mut out = group_drops(snapshot, items, explicit)?;
    out.retain(|pos, _| keep(pos));
    Ok(out)
}

/// 按外层世界坐标划分可见区块，并为每堆掉落写入所属维度、空间、参考系、局部坐标与采样时刻。
///
/// 附着空间内的掉落物使用 `decks.at(space, now_ms)` 的外层位置决定区块归属，
/// 避免把舱内局部坐标误投射到普通世界相同位置或跨空间串发。
#[allow(clippy::too_many_arguments)]
pub(super) fn group_drops_with_meta<F>(
    snapshot: &DropsSnapshot,
    items: &NameTable,
    explicit: bool,
    dim: &str,
    decks: &Decks,
    time_ms: u64,
    version: u64,
    mut keep: F,
) -> Result<PublishedDrops>
where
    F: FnMut(&ChunkPos) -> bool,
{
    let mut out = BTreeMap::<_, BTreeMap<_, _>>::new();
    for d in &snapshot.drops {
        let loc = snapshot.location_of(d.id);
        if loc.space.is_some() && loc.dim != dim {
            continue;
        }
        let Some(pos) = outer_pos_mm(decks, dim, &loc, d.pos, time_ms) else {
            continue;
        };
        let [x, y, z] = pos.map(|n| n.div_euclid(CHUNK_SIZE * 1000));
        let chunk_pos = ChunkPos::new(x, y, z);
        if !keep(&chunk_pos) {
            continue;
        }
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
        let data = if loc.is_overworld() {
            // 普通世界掉落沿用 8 字节规范载荷：静止物品不因时钟或发布号变化而重编码区块，
            // 并与 `build_publications` 整帧重建逐字节一致。
            encode_drop_payload(DropPayload {
                item_slot: slot,
                count: d.count,
            })
            .to_vec()
        } else {
            let local_mm = local_pos_mm(d.pos).context("drop local pos outside range")?;
            encode_drop_meta(&DropMeta {
                item_slot: slot,
                count: d.count,
                dim: loc.dim,
                space_id: loc.space,
                frame: loc.frame,
                local_pos_mm: local_mm,
                time_ms,
                version,
            })
            .map_err(|e| anyhow::anyhow!("encode drop meta: {e:?}"))?
        };
        ensure!(
            out.entry(chunk_pos)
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
    (revision, seed): (u64, i64),
    chunks: &BTreeMap<ChunkPos, Chunk>,
    drops: Option<&DropsSnapshot>,
    blocks: &Arc<NameTable>,
    items: &Arc<NameTable>,
    explicit_items: bool,
) -> Result<(PublicationMap, PublishedDrops)> {
    let by_chunk = match drops {
        Some(snapshot) => group_drops_in(snapshot, items, explicit_items, |pos| {
            positions.contains(pos)
        })?,
        None => BTreeMap::new(),
    };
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
            entities: by_chunk.get(&pos).cloned().unwrap_or_default(),
            tones: chunk_water_tones(seed, pos),
        };
        out.insert(
            pos,
            Arc::new(Publication::new_with_items(
                scene,
                blocks.clone(),
                items.clone(),
            )?),
        );
    }
    Ok((out, by_chunk))
}
