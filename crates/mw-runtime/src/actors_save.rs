//! 底座被动生物状态域存读档与 `"actor"` 种类名称表重映射编解码。

use crate::{ActorBook, NameRemap, NameTable, Reader, Registry, StateStore, Writer, ACTOR_KIND};
use std::collections::BTreeMap;

/// 存档中保存生物台账的状态域名称。
pub const ACTORS_DOMAIN: &str = "actors";
/// 存档中保存 `"actor"` 种类名称表的状态域名称。
pub const ACTOR_NAMES_DOMAIN: &str = "actor_names";
/// 存档中保存被动生物整数时钟的状态域名称。
pub const ACTOR_CLOCK_DOMAIN: &str = "actor_clock";

const NAMES_VERSION: u32 = 1;
const CLOCK_VERSION: u32 = 1;

/// 编码 `"actor"` 种类名称表（版本 1，小端）。
pub fn encode_actor_names(table: &NameTable) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(NAMES_VERSION).u32(table.names().len() as u32);
    for name in table.names() {
        w.str(name);
    }
    w.finish()
}

/// 解码 `"actor"` 种类名称表（版本 1，小端）。
pub fn decode_actor_names(bytes: &[u8]) -> Result<NameTable, String> {
    let mut r = Reader::new(bytes);
    let version = r.u32()?;
    if version != NAMES_VERSION {
        return Err(format!("不支持的生物名称表版本 {version}"));
    }
    let count = r.u32()? as usize;
    if count > bytes.len() {
        return Err("生物名称表数量越界".into());
    }
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        names.push(r.str()?.to_owned());
    }
    if !r.is_empty() {
        return Err("生物名称表末尾有多余字节".into());
    }
    NameTable::from_names(names).map_err(|e| format!("生物名称表无效：{e:?}"))
}

/// 同一批次保存生物台账、种类名称和整数游戏时钟。
pub fn save_to_store(
    store: &mut dyn StateStore,
    registry: &Registry,
    book: &ActorBook,
    sim_ms: u64,
) -> Result<(), String> {
    let table = registry
        .names(ACTOR_KIND)
        .ok_or_else(|| "缺少生物名称表".to_owned())?;
    let mut book_w = Writer::new();
    book.encode(&mut book_w);
    let mut clock_w = Writer::new();
    clock_w.u32(CLOCK_VERSION).u64(sim_ms);
    store
        .write_state(ACTOR_NAMES_DOMAIN, &encode_actor_names(table))
        .map_err(|e| e.to_string())?;
    store
        .write_state(ACTOR_CLOCK_DOMAIN, &clock_w.finish())
        .map_err(|e| e.to_string())?;
    store
        .write_state(ACTORS_DOMAIN, &book_w.finish())
        .map_err(|e| e.to_string())
}

/// 按登记名称还原生物台账和游戏时钟，拒绝没有对应定义的生物种类。
pub fn load_from_store(
    store: &mut dyn StateStore,
    registry: &Registry,
) -> Result<(ActorBook, u64), String> {
    let Some(raw_book) = store.read_state(ACTORS_DOMAIN).map_err(|e| e.to_string())? else {
        return Ok((ActorBook::new(), 0));
    };
    let persisted_table = match store
        .read_state(ACTOR_NAMES_DOMAIN)
        .map_err(|e| e.to_string())?
    {
        Some(bytes) => decode_actor_names(&bytes)?,
        None => registry
            .names(ACTOR_KIND)
            .cloned()
            .ok_or_else(|| "缺少默认生物名称表".to_owned())?,
    };
    let persisted = BTreeMap::from([(ACTOR_KIND.to_owned(), persisted_table)]);
    let remap = NameRemap::build(&persisted, registry);
    let mut r = Reader::new(&raw_book);
    let book = ActorBook::decode_mapped(&mut r, Some(&remap))?;
    let sim_ms = match store
        .read_state(ACTOR_CLOCK_DOMAIN)
        .map_err(|e| e.to_string())?
    {
        Some(bytes) => {
            let mut cr = Reader::new(&bytes);
            let version = cr.u32()?;
            if version != CLOCK_VERSION {
                return Err(format!("不支持的生物时钟版本 {version}"));
            }
            let ms = cr.u64()?;
            if !cr.is_empty() {
                return Err("生物时钟末尾有多余字节".into());
            }
            ms
        }
        None => 0,
    };
    Ok((book, sim_ms))
}
