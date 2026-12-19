//! 服务启动时从已完成的存档构建授权场景。网络线程只读取预编码的区块和可见实体。
use anyhow::{anyhow, bail, ensure, Context, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_mod_drops::{DropsModule, DropsSnapshot, DropsSystem};
use mw_network::sync::{Entity, Publication, Scene, SyncService};
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_wire::{encode_drop_payload, DropPayload, DROP_ENTITY_KIND};
use mw_world::{BlockDef, ChunkPos, NameTable, Registry, CHUNK_SIZE};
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
    let mut names = names.into_iter();
    ensure!(
        names.next() == Some("base:air"),
        "missing air in block table"
    );
    let mut blocks = Registry::new();
    for name in names {
        ensure!(!name.is_empty(), "empty block name");
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    Ok(blocks)
}

// 状态存储遇到损坏文件时会隔离文件。先复制必要的域，确保发布端从不改动原存档。
fn drops(dir: &Path) -> Result<DropsSnapshot> {
    let temp = tempfile::tempdir()?;
    let mut store = DirStore::create(temp.path(), &Registry::new(), WorldMeta::default())?;
    for name in ["runtime-meta", "base-drops", "base-drops_alt", "drops"] {
        let file = format!("state.{name}.mws");
        let src = dir.join(&file);
        if src.try_exists()? {
            fs::copy(src, temp.path().join(file))?;
        }
    }
    let runtime = store.read_state("runtime-meta")?.is_some();
    let active = temp.path().join("state.base-drops.mws").try_exists()?
        || temp.path().join("state.base-drops_alt.mws").try_exists()?;
    let legacy = store.read_state("drops")?;
    ensure!(!active || runtime, "missing runtime metadata");
    ensure!(!active || legacy.is_none(), "ambiguous drops domains");
    if let Some(bytes) = legacy {
        let mut drops = DropsSystem::empty();
        drops.load_legacy(&bytes).map_err(|e| anyhow!(e))?;
        return Ok(mw_runtime::System::snapshot(&drops));
    }
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut world = set
        .build(WorldConfig::default())
        .map_err(|e| anyhow!("drops module {e:?}"))?;
    world
        .load(&mut store)
        .map_err(|e| anyhow!("invalid saved drops {e:?}"))?;
    Ok(world
        .snapshot::<DropsSnapshot>()
        .context("missing drops")?
        .1
        .clone())
}

fn build_item_table(meta: &WorldMeta, snapshot: &DropsSnapshot) -> Result<NameTable> {
    if let Some(raw) = meta.records.get("items.names") {
        let names: Vec<String> = raw
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        let mut seen = BTreeSet::new();
        for name in &names {
            ensure!(seen.insert(name.as_str()), "duplicate item name {name}");
        }
        return Ok(NameTable::from_names(names));
    }
    let mut ids: BTreeSet<u32> = BTreeSet::new();
    for d in &snapshot.drops {
        ids.insert(d.item);
    }
    let names: Vec<String> = ids
        .into_iter()
        .map(|id| format!("base:legacy_item_{id}"))
        .collect();
    Ok(NameTable::from_names(names))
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
                "drop item {} missing from items.names",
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

fn validate_save_metadata(dir: &Path, meta: &WorldMeta) -> Result<()> {
    ensure!(
        !dir.join("migrate.journal").try_exists()?,
        "save has pending migration journal"
    );
    if let Some(raw) = meta.records.get("generator.version") {
        let version: u32 = raw
            .parse()
            .with_context(|| format!("invalid generator.version record: {raw}"))?;
        ensure!(version > 0, "generator.version must be greater than 0");
        ensure!(
            matches!(version, 1 | 2),
            "unsupported generator.version: {version}"
        );
    }
    if let Some(preset) = meta.records.get("generator.preset") {
        ensure!(
            !preset.trim().is_empty(),
            "generator.preset must not be blank"
        );
    }
    Ok(())
}

pub(super) fn service(dir: &Path, file: &Path) -> Result<SyncService> {
    let (revision, grants) = access(file)?;
    let meta = WorldMeta::from_text(&fs::read_to_string(dir.join("world.txt"))?)?;
    validate_save_metadata(dir, &meta)?;
    let blocks = registry(meta.names.names().iter().map(String::as_str))?;
    let store = DirStore::open(dir, &blocks)?;
    ensure!(store.meta() == &meta, "world changed during publication");
    let names = Arc::new(NameTable::from_registry(&blocks));
    let snapshot = drops(dir)?;
    let has_explicit_table = meta.records.contains_key("items.names");
    let items = Arc::new(build_item_table(&meta, &snapshot)?);
    let mut visible = entities(snapshot, &items, has_explicit_table)?;
    let mut publications = BTreeMap::new();
    for &(_, pos) in &grants.visible {
        if publications.contains_key(&pos) {
            continue;
        }
        let chunk = store
            .read_checked(pos)?
            .with_context(|| format!("chunk {pos:?} is not saved"))?;
        let entities = visible.remove(&pos).unwrap_or_default();
        let scene = Scene {
            pos,
            revision,
            chunk,
            entities,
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
