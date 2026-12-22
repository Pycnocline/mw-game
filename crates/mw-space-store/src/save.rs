//! 存档：每个空间按 64 格见方分页，只重写改过的页。
//!
//! 每页自带用到的方块名称，换登记顺序后没重写的旧页照样读得对。编号、首尾相接尺寸和附加数据
//! 放在目录里，每次都写。
use crate::space::{page_of, Space, Wrap, LIMIT};
use crate::spaces::{SpaceKey, Spaces};
use mw_save::paged::{read_paged, write_paged, PageLedger};
use mw_save::{decode_chunk, encode_chunk, Reader, SaveError, StateStore, Writer};
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, NameTable, AIR};
use std::collections::{BTreeMap, BTreeSet};

/// 存档里的域名。
pub const DOMAIN: &str = "spaces";

const FORMAT: u32 = 1;

/// 页坐标的偏移，让三个分量都非负，各占 10 位。
const BIAS: i32 = 512;

/// 本进程上次写出或读入的记录，读档得到，之后每次写档都交回来。
#[derive(Default)]
pub struct SaveLedger(PageLedger);

type Page = [i32; 3];

fn page_key(space: SpaceKey, page: Page) -> u64 {
    let pack = |k: u64, v: i32| (k << 10) | u64::from((v + BIAS).unsigned_abs());
    page.into_iter().fold(u64::from(space.0), pack)
}

fn unpack(key: u64) -> (SpaceKey, Page) {
    let part = |shift: u32| ((key >> shift) & 1023) as i32 - BIAS;
    (SpaceKey((key >> 30) as u32), [part(20), part(10), part(0)])
}

pub(crate) fn corrupt(what: impl std::fmt::Display) -> SaveError {
    SaveError::Corrupt(format!("附着空间：{what}"))
}

impl Spaces {
    /// 写档，返回实际重写的页数。从来没有过空间时什么也不写。调用方负责把它和其他域放进同一次提交。
    ///
    /// # Errors
    ///
    /// 存储写失败时返回原因。没写成的页下次会再写。
    pub fn save(
        &mut self,
        store: &mut dyn StateStore,
        ledger: &mut SaveLedger,
        registry: &dyn BlockRegistry,
    ) -> Result<usize, SaveError> {
        // 编号只增不减，还没发过编号就是从来没有过空间，存档里也不会有旧内容要清。
        if self.next == Self::default().next {
            return Ok(0);
        }
        for space in self.all.values_mut() {
            let used: BTreeSet<Page> = space
                .chunks()
                .filter(|(_, chunk)| !chunk.is_empty())
                .map(|(p, _)| page_of(p.origin()))
                .collect();
            for page in std::mem::take(&mut space.touched) {
                self.revision += 1;
                space.pages.insert(page, self.revision);
            }
            space.pages.retain(|page, _| used.contains(page));
        }
        let mut root = Writer::new();
        root.u32(FORMAT).u32(self.next).u64(self.revision);
        root.u32(self.all.len() as u32);
        let mut pages = Vec::new();
        for (&key, space) in &self.all {
            let [x, z] = space.wrap.map_or([0, 0], Wrap::sizes);
            root.u32(key.0).i32(x).i32(z).bytes(&space.note);
            let list = space.pages.iter();
            pages.extend(list.map(|(page, rev)| (page_key(key, *page), *rev)));
        }
        let all = &self.all;
        let mut encode = |key: u64| {
            let (space, page) = unpack(key);
            all.get(&space)
                .map_or_else(Vec::new, |s| encode_page(s, page, registry))
        };
        let root = root.finish();
        let written = write_paged(store, DOMAIN, &root, &pages, &mut ledger.0, &mut encode)?;
        Ok(written.encoded)
    }

    /// 读档。没存过时返回空表。第三项是当前登记表里找不到、已换成空气的方块名称。
    ///
    /// # Errors
    ///
    /// 内容损坏或格式更新时返回原因，不返回读了一半的结果。
    pub fn load(
        store: &mut dyn StateStore,
        registry: &dyn BlockRegistry,
    ) -> Result<(Self, SaveLedger, Vec<String>), SaveError> {
        let Some(directory) = store.read_state(DOMAIN)? else {
            return Ok(Default::default());
        };
        let saved = read_paged(store, DOMAIN, &directory)?;
        let mut spaces = decode_root(&saved.root)?;
        let mut missing = BTreeSet::new();
        for (key, revision, bytes) in saved.pages {
            let (id, page) = unpack(key);
            let space = spaces
                .get_mut(id)
                .ok_or_else(|| corrupt("有一页不属于任何空间"))?;
            decode_page(space, page, &bytes, registry, &mut missing)?;
            space.pages.insert(page, revision);
        }
        let ledger = SaveLedger(saved.ledger);
        Ok((spaces, ledger, missing.into_iter().collect()))
    }
}

fn decode_root(bytes: &[u8]) -> Result<Spaces, SaveError> {
    let mut r = Reader::new(bytes);
    let format = r.u32().map_err(corrupt)?;
    if format != FORMAT {
        return Err(SaveError::Version(format));
    }
    let mut spaces = Spaces {
        next: r.u32().map_err(corrupt)?,
        revision: r.u64().map_err(corrupt)?,
        all: BTreeMap::new(),
    };
    let count = r.u32().map_err(corrupt)? as usize;
    if count > bytes.len() / 16 {
        return Err(corrupt("空间数量超出目录长度"));
    }
    for _ in 0..count {
        let key = SpaceKey(r.u32().map_err(corrupt)?);
        let (x, z) = (r.u32().map_err(corrupt)?, r.u32().map_err(corrupt)?);
        let wrap = match (x, z) {
            (0, 0) => None,
            _ => Some(Wrap::new(x, z).ok_or_else(|| corrupt("首尾相接的尺寸不对"))?),
        };
        let mut space = Space::new(wrap);
        space.note = r.bytes().map_err(corrupt)?.to_vec();
        if key.0 >= spaces.next || spaces.all.insert(key, space).is_some() {
            return Err(corrupt("空间编号重复或超出范围"));
        }
    }
    if !r.is_empty() {
        return Err(corrupt("目录之后还有多余的字节"));
    }
    Ok(spaces)
}

/// 一页：用到的方块名称，然后是各区块。
pub(crate) fn encode_page(space: &Space, page: Page, registry: &dyn BlockRegistry) -> Vec<u8> {
    let mut chunks: Vec<(ChunkPos, &Chunk)> = space
        .chunks()
        .filter(|(p, c)| page_of(p.origin()) == page && !c.is_empty())
        .collect();
    chunks.sort_by_key(|(p, _)| *p);
    // 空气固定排第一，与名称表的约定一致。
    let mut used: Vec<BlockId> = chunks.iter().flat_map(|(_, c)| c.present()).collect();
    used.push(AIR);
    used.sort_unstable();
    used.dedup();
    let mut w = Writer::new();
    w.u32(used.len() as u32);
    for id in &used {
        w.str(registry.def(*id).map_or("", |d| d.name.as_str()));
    }
    let local = |id: BlockId| BlockId(used.binary_search(&id).unwrap_or(0) as u32);
    w.u32(chunks.len() as u32);
    for (p, chunk) in chunks {
        w.pos(p.origin()).bytes(&encode_chunk(chunk, &local));
    }
    w.finish()
}

pub(crate) fn decode_page(
    space: &mut Space,
    page: Page,
    bytes: &[u8],
    registry: &dyn BlockRegistry,
    missing: &mut BTreeSet<String>,
) -> Result<(), SaveError> {
    let mut r = Reader::new(bytes);
    let mut names = Vec::new();
    let name_count = r.u32().map_err(corrupt)? as usize;
    if name_count > bytes.len() / 4 {
        return Err(corrupt("方块名称数量超出页长度"));
    }
    for _ in 0..name_count {
        names.push(r.str().map_err(corrupt)?.to_string());
    }
    let remap = NameTable::from_names(names).remap_to(registry);
    missing.extend(remap.missing().iter().cloned());
    let chunk_count = r.u32().map_err(corrupt)? as usize;
    if chunk_count > bytes.len() / 16 {
        return Err(corrupt("区块数量超出页长度"));
    }
    for _ in 0..chunk_count {
        let at = r.pos().map_err(corrupt)?;
        if page_of(at) != page || space.normalize(at) != at || at.chunk().origin() != at {
            return Err(corrupt("区块位置不对"));
        }
        let chunk = decode_chunk(r.bytes().map_err(corrupt)?, &remap)?;
        space.world.insert_chunk(at.chunk(), chunk);
    }
    if !r.is_empty() {
        return Err(corrupt("页之后还有多余的字节"));
    }
    Ok(())
}

// 页坐标每个分量只有 10 位，范围放大时要一起改。
const _: () = assert!(LIMIT / 64 == BIAS);
