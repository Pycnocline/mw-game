//! 服务启动时从一致快照存档构建授权场景。网络线程只读取预编码的区块和可见实体。
use anyhow::{bail, ensure, Context, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_mod_drops::DropsSnapshot;
use mw_network::save_read::{block_registry, load_consistent_save, PublishOptions};
use mw_network::sync::{Entity, Publication, Scene, SyncService};
use mw_session::PlayerId;
use mw_wire::{encode_drop_payload, DropPayload, DROP_ENTITY_KIND};
use mw_world::{ChunkPos, NameTable, Registry, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path, sync::Arc};

type Digest = [u8; 32];

#[derive(Default)]
struct Grants {
    tickets: BTreeMap<Digest, (PlayerId, u64)>,
    visible: BTreeSet<(PlayerId, ChunkPos)>,
}

fn hash(ticket: &Digest) -> Digest {
    digest(&SHA256, ticket)
        .as_ref()
        .try_into()
        .expect("SHA-256")
}

fn access(path: &Path) -> Result<(u64, Grants)> {
    let text = fs::read_to_string(path)?;
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    let version: u64 = lines
        .next()
        .and_then(|line| line.strip_prefix("revision "))
        .context("missing scene revision")?
        .parse()?;
    ensure!(version > 0, "invalid scene revision");
    let mut grants = Grants::default();
    let mut players = BTreeMap::new();
    for line in lines {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let &[token, id, generation, x, y, z] = fields.as_slice() else {
            bail!("expected ticket SHA-256, player, generation and three chunk coordinates");
        };
        ensure!(
            token.len() == 64 && token.is_ascii(),
            "invalid ticket digest"
        );
        let mut key = [0u8; 32];
        for (i, byte) in key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&token[i * 2..i * 2 + 2], 16)?;
        }
        let player = PlayerId(id.parse()?);
        let generation: u64 = generation.parse()?;
        ensure!(
            player.0 != 0 && generation > 0 && key != hash(&[0; 32]),
            "invalid grant"
        );
        let grant = (player, generation);
        ensure!(
            grants
                .tickets
                .insert(key, grant)
                .is_none_or(|old| old == grant)
                && players.insert(player, key).is_none_or(|old| old == key),
            "ambiguous player ticket"
        );
        grants
            .visible
            .insert((player, ChunkPos::new(x.parse()?, y.parse()?, z.parse()?)));
    }
    ensure!(!grants.visible.is_empty(), "access list is empty");
    Ok((version, grants))
}

pub(super) fn registry<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Registry> {
    block_registry(names)
}

fn build_item_table(explicit: &[String], snapshot: &DropsSnapshot) -> NameTable {
    if !explicit.is_empty() {
        return NameTable::from_names(explicit.to_vec());
    }
    let mut ids: BTreeSet<u32> = BTreeSet::new();
    for d in &snapshot.drops {
        ids.insert(d.item);
    }
    let names: Vec<String> = ids
        .into_iter()
        .map(|id| format!("base:legacy_item_{id}"))
        .collect();
    NameTable::from_names(names)
}

fn entities(
    snapshot: DropsSnapshot,
    items: &NameTable,
    has_explicit_table: bool,
) -> Result<BTreeMap<ChunkPos, BTreeMap<u64, Entity>>> {
    let mut entities = BTreeMap::<_, BTreeMap<_, _>>::new();
    for d in snapshot.drops {
        let mm = d.pos.map(|p| (f64::from(p) * 1000.).floor());
        ensure!(
            mm.iter()
                .all(|&n| n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)),
            "drop outside scene range"
        );
        let pos = mm.map(|n| n as i32);
        let [x, y, z] = pos.map(|n| n.div_euclid(CHUNK_SIZE * 1000));
        let item_slot = if has_explicit_table {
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
            item_slot,
            count: d.count,
        })
        .to_vec();
        let e = Entity {
            kind: DROP_ENTITY_KIND,
            pos,
            data,
        };
        ensure!(
            entities
                .entry(ChunkPos::new(x, y, z))
                .or_default()
                .insert(d.id, e)
                .is_none(),
            "duplicate drop"
        );
    }
    Ok(entities)
}

pub(super) fn service(dir: &Path, file: &Path, opts: &PublishOptions) -> Result<SyncService> {
    let (revision, grants) = access(file)?;
    let positions: BTreeSet<ChunkPos> = grants.visible.iter().map(|&(_, pos)| pos).collect();
    let mut save = load_consistent_save(dir, &positions, opts)?;
    let names = Arc::new(NameTable::from_registry(&save.blocks));
    let has_explicit_table = !save.item_names.is_empty();
    let items = Arc::new(build_item_table(&save.item_names, &save.drops));
    let mut visible = entities(save.drops, &items, has_explicit_table)?;
    let mut publications = BTreeMap::new();
    for pos in positions {
        let chunk = save
            .chunks
            .remove(&pos)
            .with_context(|| format!("chunk {pos:?} is not saved"))?;
        let entities = visible.remove(&pos).unwrap_or_default();
        let scene = Scene {
            pos,
            revision,
            chunk,
            entities,
            tones: None,
        };
        publications.insert(
            pos,
            Publication::new_with_items(scene, names.clone(), items.clone())?,
        );
    }
    Ok(SyncService::new(
        move |ticket, pos| {
            let &(player, generation) = grants.tickets.get(&hash(ticket))?;
            grants
                .visible
                .contains(&(player, pos))
                .then_some((player, generation))
        },
        move |_, pos| publications.get(&pos).cloned(),
    ))
}

#[cfg(test)]
mod tests;
