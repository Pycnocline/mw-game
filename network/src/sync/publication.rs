//! 发布端在世界线程之外预先编码整帧和差量。网络回调只获得只读副本。
use super::wire;
use anyhow::{ensure, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_wire::{
    decode_drop_payload, encode_delta, encode_entities, encode_full, encode_item_table,
    encode_table, try_seal, ChunkDelta, EntityDelta, EntityOp, ItemTableUpdate, Kind, TableUpdate,
    DROP_ENTITY_KIND, WIRE_VERSION,
};
use mw_world::{BlockId, Chunk, ChunkPos, NameTable, WaterTones};
use std::{collections::BTreeMap, sync::Arc};

// 发布时就为长度与内容标签留出空间。标签只覆盖帧，保持既有线格式与缓存基准。
const HEADER: usize = 4 + 32;

fn envelope(mut encoded: Vec<u8>, tag: [u8; 32]) -> Arc<[u8]> {
    let len = (encoded.len() - 4) as u32;
    encoded[..4].copy_from_slice(&len.to_le_bytes());
    encoded[4..HEADER].copy_from_slice(&tag);
    encoded.into()
}

/// 宿主已筛选为当前玩家可见的实体。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entity {
    /// 由宿主内容表分配的类型。
    pub kind: u16,
    /// 整数位置，单位由宿主统一定义。
    pub pos: [i32; 3],
    /// 实体的公开数据。
    pub data: Vec<u8>,
}

/// 单个区块及该处可见实体的同一版本。方块或实体变化时，宿主必须提高修订号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    /// 区块位置。
    pub pos: ChunkPos,
    /// 场景修订号，从一开始，与区块本地写计数无关。
    pub revision: u64,
    /// 方块内容，发布时按服务端名称表寻址，接收后映射为本地编号。
    pub chunk: Chunk,
    /// 按实体编号索引。
    pub entities: BTreeMap<u64, Entity>,
    /// 按列水色，只随整帧发送；生成后不变。
    pub tones: Option<WaterTones>,
}

/// 当前整帧和可选的上一版差量。跨线程传递时只克隆共享引用。
#[derive(Clone)]
pub struct Publication {
    current: Arc<Scene>,
    names: Arc<NameTable>,
    items: Arc<NameTable>,
    tag: [u8; 32],
    full: Arc<[u8]>,
    unchanged: Arc<[u8]>,
    delta: Option<([u8; 32], Arc<[u8]>)>,
}

impl Publication {
    /// 建立首版发布。名称表的下标必须与服务端方块编号一致；不含物品名称表。
    pub fn new(current: Scene, names: Arc<NameTable>) -> Result<Self> {
        Self::new_with_items(current, names, Arc::new(NameTable::default()))
    }

    /// 建立携带方块与物品名称表的首版发布，并校验全部掉落物实体载荷。
    pub fn new_with_items(
        current: Scene,
        names: Arc<NameTable>,
        items: Arc<NameTable>,
    ) -> Result<Self> {
        validate_scene(&current, &names, &items)?;
        let full = encode(&current, None, &names, None, &items, None)?;
        let tag = digest(&SHA256, &full[HEADER..]).as_ref().try_into()?;
        Ok(Self {
            current: Arc::new(current),
            names,
            items,
            tag,
            full: envelope(full, tag),
            unchanged: envelope(vec![0; HEADER], tag),
            delta: None,
        })
    }

    /// 发布下一版本（沿用当前方块与物品名称表）。只有对同一整帧的差量更小才保留它。
    pub fn advance(&mut self, next: Scene) -> Result<()> {
        let names = self.names.clone();
        let items = self.items.clone();
        self.advance_with_tables(next, names, items)
    }

    /// 发布下一版本并支持名称表只追加扩展；差量帧仅发送新增后缀，未增长时不重发。
    pub fn advance_with_tables(
        &mut self,
        next: Scene,
        names: Arc<NameTable>,
        items: Arc<NameTable>,
    ) -> Result<()> {
        ensure!(
            next.pos == self.pos() && next.revision > self.current.revision,
            "scene must advance"
        );
        ensure_append_only("block", &self.names, &names)?;
        ensure_append_only("item", &self.items, &items)?;
        let mut newer = Self::new_with_items(next, names, items)?;
        if let Ok(diff) = encode(
            &newer.current,
            Some(&self.current),
            &newer.names,
            Some(&self.names),
            &newer.items,
            Some(&self.items),
        ) {
            if diff.len() < newer.full.len() {
                newer.delta = Some((self.tag, envelope(diff, newer.tag)));
            }
        }
        *self = newer;
        Ok(())
    }

    pub(crate) fn tones(&self) -> Option<WaterTones> {
        self.current.tones
    }

    pub(super) fn pos(&self) -> ChunkPos {
        self.current.pos
    }

    pub(super) fn reply(&self, tag: [u8; 32]) -> Arc<[u8]> {
        if tag == self.tag {
            self.unchanged.clone()
        } else if let Some((_, d)) = self.delta.as_ref().filter(|(base, _)| *base == tag) {
            d.clone()
        } else {
            self.full.clone()
        }
    }

    #[cfg(test)]
    pub(crate) fn reply_for_test(&self, tag: [u8; 32]) -> Vec<u8> {
        self.reply(tag).to_vec()
    }
}

fn validate_scene(current: &Scene, names: &NameTable, items: &NameTable) -> Result<()> {
    ensure!(current.revision > 0, "invalid scene revision");
    ensure!(
        current
            .chunk
            .iter()
            .all(|(_, b)| (b.0 as usize) < names.names().len()),
        "missing block name"
    );
    let item_len = u32::try_from(items.names().len())?;
    for entity in current.entities.values() {
        if entity.kind == DROP_ENTITY_KIND {
            wire(decode_drop_payload(&entity.data, item_len))?;
        }
    }
    Ok(())
}

fn ensure_append_only(label: &str, old: &NameTable, new: &NameTable) -> Result<()> {
    let old_names = old.names();
    let new_names = new.names();
    ensure!(
        new_names.len() >= old_names.len() && new_names[..old_names.len()] == old_names[..],
        "{label} table must be append-only"
    );
    Ok(())
}

fn frame(out: &mut Vec<u8>, kind: Kind, payload: &[u8]) -> Result<()> {
    let bytes = wire(try_seal(WIRE_VERSION, kind, payload))?;
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(())
}

fn encode(
    s: &Scene,
    old: Option<&Scene>,
    names: &NameTable,
    old_names: Option<&NameTable>,
    items: &NameTable,
    old_items: Option<&NameTable>,
) -> Result<Vec<u8>> {
    let mut out = vec![0; HEADER];
    let base_blocks = old_names.map_or(0, |t| t.names().len());
    if old.is_none() || names.names().len() > base_blocks {
        let table = TableUpdate {
            base_len: base_blocks as u32,
            names: names.names()[base_blocks..].to_vec(),
        };
        frame(&mut out, Kind::Table, &encode_table(&table))?;
    }
    let base_items = old_items.map_or(0, |t| t.names().len());
    if items.names().len() > base_items {
        let table = ItemTableUpdate {
            base_len: base_items as u32,
            names: items.names()[base_items..].to_vec(),
        };
        frame(&mut out, Kind::ItemTable, &encode_item_table(&table))?;
    }
    let map = |b: BlockId| b.0;
    if let Some(base) = old {
        let diff = ChunkDelta {
            pos: s.pos,
            base_rev: base.revision,
            new_rev: s.revision,
            runs: mw_wire::diff(&base.chunk, &s.chunk, &map),
        };
        frame(&mut out, Kind::ChunkDelta, &encode_delta(&diff))?;
    } else {
        if let Some(tones) = &s.tones {
            frame(&mut out, Kind::WaterTones, tones)?;
        }
        frame(
            &mut out,
            Kind::ChunkFull,
            &encode_full(s.pos, s.revision, &s.chunk, &map),
        )?;
    }
    let ops = entity_ops(s, old);
    let changes = EntityDelta {
        base_rev: old.map_or(0, |p| p.revision),
        new_rev: s.revision,
        ops,
    };
    frame(&mut out, Kind::Entity, &encode_entities(&changes))?;
    Ok(out)
}

fn entity_ops(s: &Scene, old: Option<&Scene>) -> Vec<EntityOp> {
    let mut ops = Vec::new();
    if let Some(base) = old {
        for (&id, e) in &base.entities {
            if s.entities.get(&id).is_none_or(|n| n.kind != e.kind) {
                ops.push(EntityOp::Despawn { id });
            }
        }
    }
    for (&id, e) in &s.entities {
        if let Some(prev) = old
            .and_then(|b| b.entities.get(&id))
            .filter(|p| p.kind == e.kind)
        {
            if e.pos != prev.pos {
                ops.push(EntityOp::Move { id, pos: e.pos });
            }
            if e.data != prev.data {
                ops.push(EntityOp::Data {
                    id,
                    data: e.data.clone(),
                });
            }
        } else {
            ops.push(EntityOp::Spawn {
                id,
                kind: e.kind,
                pos: e.pos,
                data: e.data.clone(),
            });
        }
    }
    ops
}

#[cfg(test)]
mod tests;
