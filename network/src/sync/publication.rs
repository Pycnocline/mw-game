//! 发布端在世界线程之外预先编码整帧和差量。网络回调只获得只读副本。
use super::tables::TableHead;
use super::wire;
use anyhow::{ensure, Result};
use mw_wire::{decode_drop_payload, DROP_ENTITY_KIND};
use mw_world::{Chunk, ChunkPos, NameTable, WaterTones};
mod encode;
pub(super) use encode::table_frames;
use encode::{encode_diff, encode_full_scene};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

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

/// 成批回复里的一块。
pub(crate) struct Part {
    /// 整帧要靠它解读，正文里不带名称表也不带标签；差量和“没变”时为空。
    pub(crate) head: Option<Arc<TableHead>>,
    /// 整帧正文，或带标签的差量；为空表示没变。
    pub(crate) bytes: Arc<[u8]>,
}

/// 当前整帧和可选的上一版差量。跨线程传递时只克隆共享引用。
#[derive(Clone)]
pub struct Publication {
    current: Arc<Scene>,
    names: Arc<NameTable>,
    items: Arc<NameTable>,
    tag: [u8; 32],
    head: Arc<TableHead>,
    /// 不含名称表的整帧正文。
    body: Arc<[u8]>,
    /// 连同名称表的整帧，单块请求第一次用到时才拼出来。
    full: Arc<OnceLock<Arc<[u8]>>>,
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
        let head = TableHead::shared(&names, &items)?;
        let body = encode_full_scene(&current)?;
        let tag = head.tag(&body);
        Ok(Self {
            current: Arc::new(current),
            names,
            items,
            tag,
            head,
            body: body.into(),
            full: Arc::default(),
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
        if let Ok(diff) = encode_diff(
            (&newer.current, &self.current),
            (&newer.names, &self.names),
            (&newer.items, &self.items),
        ) {
            if diff.len() < newer.body.len() + HEADER {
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
            let whole = || {
                let head: &[u8] = &self.head.frames;
                envelope([&[0; HEADER], head, &self.body].concat(), self.tag)
            };
            self.full.get_or_init(whole).clone()
        }
    }

    /// 成批回复用的内容：名称表只给引用，由回复整体决定带不带。
    pub(crate) fn part(&self, tag: [u8; 32]) -> Part {
        let (head, bytes) = if tag == self.tag {
            (None, Arc::default())
        } else if let Some((_, d)) = self.delta.as_ref().filter(|(base, _)| *base == tag) {
            // 单块回复开头的四字节总长，成批回复自己记。
            (None, d[4..].into())
        } else {
            (Some(self.head.clone()), self.body.clone())
        };
        Part { head, bytes }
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

#[cfg(test)]
mod tests;
