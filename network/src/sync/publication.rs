//! 发布端在世界线程之外预先编码整帧和差量。网络回调只获得只读副本。
use super::wire;
use anyhow::{ensure, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_wire::{
    encode_delta, encode_entities, encode_full, encode_table, try_seal, ChunkDelta, EntityDelta,
    EntityOp, Kind, TableUpdate, WIRE_VERSION,
};
use mw_world::{BlockId, Chunk, ChunkPos, NameTable};
use std::{collections::BTreeMap, sync::Arc};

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
}

/// 当前整帧和可选的上一版差量。跨线程传递时只克隆共享引用。
#[derive(Clone)]
pub struct Publication {
    current: Arc<Scene>,
    names: Arc<NameTable>,
    tag: [u8; 32],
    full: Arc<[u8]>,
    delta: Option<([u8; 32], Arc<[u8]>)>,
}
impl Publication {
    /// 建立首版发布。名称表的下标必须与服务端方块编号一致。
    pub fn new(current: Scene, names: Arc<NameTable>) -> Result<Self> {
        ensure!(current.revision > 0, "invalid scene revision");
        ensure!(
            current
                .chunk
                .iter()
                .all(|(_, b)| (b.0 as usize) < names.names().len()),
            "missing block name"
        );
        let full = encode(&current, None, &names)?;
        let tag = digest(&SHA256, &full).as_ref().try_into()?;
        Ok(Self {
            current: Arc::new(current),
            names,
            tag,
            full: full.into(),
            delta: None,
        })
    }
    /// 发布下一版本。只有对同一整帧的差量更小才保留它。
    pub fn advance(&mut self, next: Scene) -> Result<()> {
        ensure!(
            next.pos == self.pos() && next.revision > self.current.revision,
            "scene must advance"
        );
        let mut newer = Self::new(next, self.names.clone())?;
        if let Ok(diff) = encode(&newer.current, Some(&self.current), &self.names) {
            if diff.len() < newer.full.len() {
                newer.delta = Some((self.tag, diff.into()));
            }
        }
        *self = newer;
        Ok(())
    }
    pub(super) fn pos(&self) -> ChunkPos {
        self.current.pos
    }
    pub(super) fn reply(&self, tag: [u8; 32]) -> Vec<u8> {
        let body = if tag == self.tag {
            &[][..]
        } else if let Some((_, d)) = self.delta.as_ref().filter(|(base, _)| *base == tag) {
            d.as_ref()
        } else {
            self.full.as_ref()
        };
        let mut out = ((32 + body.len()) as u32).to_le_bytes().to_vec();
        out.extend(self.tag);
        out.extend(body);
        out
    }
}
fn frame(out: &mut Vec<u8>, kind: Kind, payload: &[u8]) -> Result<()> {
    let bytes = wire(try_seal(WIRE_VERSION, kind, payload))?;
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(())
}
fn encode(s: &Scene, old: Option<&Scene>, names: &NameTable) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let table = TableUpdate {
        base_len: 0,
        names: names.names().to_vec(),
    };
    frame(&mut out, Kind::Table, &encode_table(&table))?;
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
        frame(
            &mut out,
            Kind::ChunkFull,
            &encode_full(s.pos, s.revision, &s.chunk, &map),
        )?;
    }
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
    let changes = EntityDelta {
        base_rev: old.map_or(0, |p| p.revision),
        new_rev: s.revision,
        ops,
    };
    frame(&mut out, Kind::Entity, &encode_entities(&changes))?;
    Ok(out)
}
