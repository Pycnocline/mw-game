//! 基于脏集与掉落物差量的两阶段发布刷新（短读锁取引用 → 无锁编码 → 短写锁替换）。

use super::{beams, AuthorityState};
use crate::authority::publish::group_drops_with_meta;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::sync::{Entity, Publication, Scene};
use anyhow::{anyhow, Context, Result};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_world::{ChunkPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 刷新所有受地形命令、掉落物或光束变更影响的区块发布；返回本次实际重编码的区块数。
pub(in crate::authority) fn refresh_publications(st: &mut AuthorityState) -> Result<usize> {
    refresh_publications_with(st, encode_publication)
}

fn encode_publication(
    base: Option<&Publication>,
    scene: Scene,
    blocks: &Arc<NameTable>,
    items: &Arc<NameTable>,
) -> Result<Publication> {
    match base {
        Some(prev) => {
            let mut next = prev.clone();
            next.advance_with_tables(scene, blocks.clone(), items.clone())?;
            Ok(next)
        }
        None => Publication::new_with_items(scene, blocks.clone(), items.clone()),
    }
}

pub(super) fn refresh_publications_with<F>(
    st: &mut AuthorityState,
    mut encode_one: F,
) -> Result<usize>
where
    F: FnMut(Option<&Publication>, Scene, &Arc<NameTable>, &Arc<NameTable>) -> Result<Publication>,
{
    let cur_terrain = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let cur_drops = st.world.revision(DROPS_ID).unwrap_or(0);
    let terrain_changed = cur_terrain != st.last_terrain_rev;
    let drops_changed = cur_drops != st.last_drops_rev;
    let beams = beams::current(st);
    let beams_changed = beams != st.published_beams;
    if !terrain_changed && !drops_changed && !beams_changed {
        return Ok(0);
    }

    let terrain = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;

    let mut dirty = BTreeSet::new();
    if terrain_changed {
        for &pos in &st.publish_dirty {
            if terrain.chunks.contains_key(&pos) {
                dirty.insert(pos);
            }
        }
    }

    // 掉落物只是挪了位置时不通知，照旧由客户端复查；多了、少了才通知。
    let mut news = dirty.clone();
    let new_drops: Option<BTreeMap<ChunkPos, BTreeMap<u64, Entity>>> = if drops_changed {
        let grouped = if st.drops_enabled {
            let now_ms = st.world.now_ms();
            let dim = st.cur_dim.as_str();
            let version = st.next_scene_rev;
            match st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) {
                Some((_, snap)) => group_drops_with_meta(
                    snap,
                    &st.items,
                    st.explicit_items,
                    dim,
                    &st.decks,
                    now_ms,
                    version,
                    |pos| terrain.chunks.contains_key(pos),
                )?,
                None => BTreeMap::new(),
            }
        } else {
            BTreeMap::new()
        };
        for (&pos, ents) in &grouped {
            let old = st.published_drops.get(&pos);
            if old != Some(ents) {
                dirty.insert(pos);
                if !old.is_some_and(|old| old.keys().eq(ents.keys())) {
                    news.insert(pos);
                }
            }
        }
        for &pos in st.published_drops.keys() {
            if !grouped.contains_key(&pos) && terrain.chunks.contains_key(&pos) {
                dirty.insert(pos);
                news.insert(pos);
            }
        }
        Some(grouped)
    } else {
        None
    };

    if beams_changed {
        for pos in beams.keys().chain(st.published_beams.keys()) {
            if beams.get(pos) != st.published_beams.get(pos) && terrain.chunks.contains_key(pos) {
                dirty.insert(*pos);
                news.insert(*pos);
            }
        }
    }

    if dirty.is_empty() {
        st.published_beams = beams;
        st.last_terrain_rev = cur_terrain;
        st.last_drops_rev = cur_drops;
        if terrain_changed {
            st.publish_dirty.clear();
        }
        return Ok(0);
    }

    let rev = st.next_scene_rev;
    let next_scene_rev = rev.checked_add(1).context("scene revision overflow")?;

    // 短读锁仅复制 Arc<Publication> 引用，不阻塞网络读线程编码。
    let bases: Vec<(ChunkPos, Option<Arc<Publication>>)> = {
        let guard = st
            .publications
            .read()
            .map_err(|_| anyhow!("publications unavailable"))?;
        dirty
            .iter()
            .map(|&pos| (pos, guard.get(&pos).map(Arc::clone)))
            .collect()
    };
    // 新载入的区块客户端自己会来取。
    for (pos, base) in &bases {
        if base.is_none() {
            news.remove(pos);
        }
    }

    // 不持任何锁执行全部脏区块编码；任一失败即刻返回，整轮不生效、修订号不前进。
    let mut staged = Vec::with_capacity(bases.len());
    for (pos, base) in bases {
        let chunk = terrain
            .chunks
            .get(&pos)
            .with_context(|| format!("missing chunk {pos:?}"))?;
        let mut entities = match &new_drops {
            Some(map) => map.get(&pos).cloned().unwrap_or_default(),
            None => st.published_drops.get(&pos).cloned().unwrap_or_default(),
        };
        entities.extend(beams.get(&pos).cloned().unwrap_or_default());
        let scene = Scene {
            pos,
            revision: rev,
            chunk: chunk.clone(),
            entities,
            tones: match &base {
                Some(b) => b.tones(),
                None => st.loaders.get(&st.cur_dim).and_then(|l| l.tones(pos)),
            },
        };
        let encoded = encode_one(base.as_deref(), scene, &st.blocks, &st.items)?;
        staged.push((pos, Arc::new(encoded)));
    }

    // 短写锁整体替换已编码好的发布对象。
    let count = staged.len();
    {
        let mut guard = st
            .publications
            .write()
            .map_err(|_| anyhow!("publications unavailable"))?;
        for (pos, pub_) in staged {
            guard.insert(pos, pub_);
        }
    }

    st.next_scene_rev = next_scene_rev;
    st.news.note(&st.cur_dim, rev, news.into_iter());
    st.published_beams = beams;
    st.last_terrain_rev = cur_terrain;
    st.last_drops_rev = cur_drops;
    if terrain_changed {
        st.publish_dirty.clear();
    }
    if let Some(map) = new_drops {
        st.published_drops = map;
    }
    st.encoded_chunks += count as u64;
    Ok(count)
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_extra;
