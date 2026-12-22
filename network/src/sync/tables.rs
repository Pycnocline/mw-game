//! 场景用到的名称表。服务端每个区块的整帧都要靠它解读，完整方块表有几十 KB，比区块正文大
//! 几十倍；这里让成批回复按摘要引用它，一个会话只传一次，两边也都只留一份。
use super::publication::table_frames;
use super::wire;
use anyhow::{ensure, Context, Result};
use aws_lc_rs::digest::{Context as Digest, SHA256};
use mw_wire::{decode_item_table, decode_table, open, ItemTable, Kind, SessionTable};
use mw_world::NameTable;
use std::sync::{Arc, Mutex, Weak};
use tokio::sync::MutexGuard;

/// 客户端最多记几份，请求里也最多报几份。
pub(crate) const MAX_KNOWN: usize = 4;
/// 服务端同时在用的名称表组合通常只有一两份。
const MAX_SHARED: usize = 16;

fn finish(hash: Digest) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(hash.finish().as_ref());
    out
}

/// 一份编好的名称表帧和它的摘要，同一组名称表的所有发布共用。
pub(crate) struct TableHead {
    pub(crate) digest: [u8; 32],
    pub(crate) frames: Arc<[u8]>,
    hash: Digest,
}

type Shared = (Weak<NameTable>, Weak<NameTable>, Weak<TableHead>);
static SHARED: Mutex<Vec<Shared>> = Mutex::new(Vec::new());

impl TableHead {
    fn new(frames: Arc<[u8]>) -> Self {
        let mut hash = Digest::new(&SHA256);
        hash.update(&frames);
        Self {
            digest: finish(hash.clone()),
            frames,
            hash,
        }
    }

    /// 取这组名称表的帧，用过的直接共用。按指针认表：表是只读的，弱引用又占着地址不会被复用。
    pub(super) fn shared(blocks: &Arc<NameTable>, items: &Arc<NameTable>) -> Result<Arc<Self>> {
        let find = |list: &[Shared]| {
            let (_, _, head) = list.iter().find(|(b, i, _)| {
                b.as_ptr() == Arc::as_ptr(blocks) && i.as_ptr() == Arc::as_ptr(items)
            })?;
            head.upgrade()
        };
        if let Some(head) = find(&SHARED.lock().unwrap_or_else(|e| e.into_inner())) {
            return Ok(head);
        }
        let head = Arc::new(Self::new(table_frames(blocks, items)?.into()));
        let mut list = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        list.retain(|(_, _, head)| head.strong_count() > 0);
        if list.len() == MAX_SHARED {
            list.remove(0);
        }
        list.push((
            Arc::downgrade(blocks),
            Arc::downgrade(items),
            Arc::downgrade(&head),
        ));
        Ok(head)
    }

    /// 名称表加上区块正文的摘要，就是场景的版本标签。
    pub(super) fn tag(&self, body: &[u8]) -> [u8; 32] {
        let mut hash = self.hash.clone();
        hash.update(body);
        finish(hash)
    }
}

/// 客户端收到并校验过的一份名称表。
pub(crate) struct Tables {
    head: TableHead,
    pub(super) blocks: SessionTable,
    pub(super) items: ItemTable,
}

impl Tables {
    /// 校验摘要并解开。摘要不符说明内容被改过，不能记下来给后面的区块用。
    pub(crate) fn parse(digest: [u8; 32], frames: &[u8]) -> Result<Self> {
        let head = TableHead::new(frames.into());
        ensure!(head.digest == digest, "name table digest mismatch");
        let (mut blocks, mut items) = (SessionTable::new(), ItemTable::new());
        let mut rest = frames;
        while !rest.is_empty() {
            let (len, tail) = rest.split_at_checked(4).context("truncated table")?;
            let len = u32::from_le_bytes(len.try_into()?) as usize;
            let (frame, tail) = tail.split_at_checked(len).context("truncated table")?;
            rest = tail;
            let (_, kind, body) = wire(open(frame))?;
            match kind {
                Kind::Table => wire(blocks.apply(&wire(decode_table(body))?))?,
                Kind::ItemTable => wire(items.apply(&wire(decode_item_table(body))?))?,
                _ => anyhow::bail!("unexpected frame among name tables"),
            }
        }
        ensure!(!blocks.is_empty(), "missing block table");
        Ok(Self {
            head,
            blocks,
            items,
        })
    }

    pub(crate) fn digest(&self) -> [u8; 32] {
        self.head.digest
    }

    pub(super) fn tag(&self, body: &[u8]) -> [u8; 32] {
        self.head.tag(body)
    }
}

/// 一个客户端会话记下的名称表，最近用到的在后。
#[derive(Default)]
pub(crate) struct KnownTables {
    list: Mutex<Vec<Arc<Tables>>>,
    first: tokio::sync::Mutex<()>,
}

impl KnownTables {
    pub(crate) fn list(&self) -> Vec<Arc<Tables>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn find(&self, digest: &[u8; 32]) -> Option<Arc<Tables>> {
        self.list().into_iter().find(|t| t.digest() == *digest)
    }

    pub(crate) fn insert(&self, tables: Arc<Tables>) {
        let mut list = self.list.lock().unwrap_or_else(|e| e.into_inner());
        list.retain(|t| t.digest() != tables.digest());
        if list.len() == MAX_KNOWN {
            list.remove(0);
        }
        list.push(tables);
    }

    /// 刚进服几批同时发出，只让抢到的那一批把表带回来，别的批等它。
    pub(crate) fn claim_first(&self) -> Option<MutexGuard<'_, ()>> {
        self.first.try_lock().ok()
    }

    /// 等带表的那一批结束，成败都返回。
    pub(crate) async fn wait_first(&self) {
        drop(self.first.lock().await);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: usize) -> Arc<NameTable> {
        let list = (0..n).map(|i| format!("base:block_{i}")).collect();
        Arc::new(NameTable::from_names(list))
    }

    #[test]
    fn the_same_tables_are_encoded_once() {
        let (blocks, items) = (names(3), names(0));
        let a = TableHead::shared(&blocks, &items).unwrap();
        let b = TableHead::shared(&blocks, &items).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let other = TableHead::shared(&names(4), &items).unwrap();
        assert_ne!(a.digest, other.digest);
        // 内容相同、地址不同的表摘要一致，客户端照样认得。
        let copy = TableHead::shared(&names(3), &items).unwrap();
        assert_eq!(a.digest, copy.digest);
    }

    #[test]
    fn parsed_tables_match_and_damage_is_rejected() {
        let head = TableHead::shared(&names(3), &names(2)).unwrap();
        let tables = Tables::parse(head.digest, &head.frames).unwrap();
        assert_eq!((tables.blocks.len(), tables.items.len()), (3, 2));
        assert_eq!(tables.tag(b"body"), head.tag(b"body"));
        assert!(Tables::parse([1; 32], &head.frames).is_err());
        assert!(Tables::parse(head.digest, &head.frames[1..]).is_err());
    }

    #[test]
    fn only_the_latest_few_tables_are_kept() {
        let known = KnownTables::default();
        let heads: Vec<_> = (1..=MAX_KNOWN + 1)
            .map(|n| TableHead::shared(&names(n), &names(0)).unwrap())
            .collect();
        for h in &heads {
            known.insert(Arc::new(Tables::parse(h.digest, &h.frames).unwrap()));
        }
        assert_eq!(known.list().len(), MAX_KNOWN);
        assert!(known.find(&heads[0].digest).is_none());
        assert!(known.find(&heads[MAX_KNOWN].digest).is_some());
    }
}
