//! 与单机 v1 三个状态域逐字节一致的成组存读，以及合并为单个系统存档的外壳。

use crate::ActorsState;
use mw_runtime::actors_save::{
    decode_actor_names, encode_actor_names, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN,
};
use mw_runtime::{ActorBook, NameTable, Reader, Writer};

const CLOCK_VERSION: u32 = 1;
const GROUP_VERSION: u32 = 1;

/// 三个旧域的名称与字节：`actors`、`actor_names`、`actor_clock`，与单机存档一致。
pub fn encode_group(state: &ActorsState) -> [(&'static str, Vec<u8>); 3] {
    let mut book = Writer::new();
    state.book.encode(&mut book);
    let mut clock = Writer::new();
    clock.u32(CLOCK_VERSION).u64(state.clock_ms);
    [
        (ACTORS_DOMAIN, book.finish()),
        (ACTOR_NAMES_DOMAIN, encode_actor_names(&state.names)),
        (ACTOR_CLOCK_DOMAIN, clock.finish()),
    ]
}

/// 从三个旧域还原，沿用 `template` 的种子与种类规格。缺 `actors` 视为空世界；
/// 缺名称表用 `template` 的；缺时钟为 0。存档里没有的新登记种类追加到名称表尾部。
pub fn decode_group(
    template: &ActorsState,
    read: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<ActorsState, String> {
    let mut names = match read(ACTOR_NAMES_DOMAIN) {
        Some(b) => decode_actor_names(&b)?,
        None => template.names.clone(),
    };
    let book = match read(ACTORS_DOMAIN) {
        Some(b) => ActorBook::decode_mapped(&mut Reader::new(&b), None)?,
        None => ActorBook::new(),
    };
    if book
        .active()
        .chain(book.parked())
        .any(|r| r.kind.0 as usize >= names.names().len())
    {
        return Err("实体种类槽位超出名称表".into());
    }
    let clock_ms = match read(ACTOR_CLOCK_DOMAIN) {
        Some(b) => {
            let mut r = Reader::new(&b);
            let v = r.u32()?;
            if v != CLOCK_VERSION {
                return Err(format!("不支持的生物时钟版本 {v}"));
            }
            let ms = r.u64()?;
            if !r.is_empty() {
                return Err("生物时钟末尾有多余字节".into());
            }
            ms
        }
        None => 0,
    };
    let current: &NameTable = &template.names;
    names
        .extend_from(current)
        .map_err(|e| format!("生物名称表无效：{e:?}"))?;
    Ok(ActorsState::assemble(
        template.seed,
        template.config.clone(),
        names,
        book,
        clock_ms,
    ))
}

/// 合并存档（`base:actors` v1）：`u32 版本` 加三个旧域字节串，按 [`encode_group`] 的顺序。
pub(crate) fn save_combined(state: &ActorsState) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(GROUP_VERSION);
    for (_, bytes) in encode_group(state) {
        w.bytes(&bytes);
    }
    w.finish()
}

/// 读合并存档。
pub(crate) fn load_combined(template: &ActorsState, bytes: &[u8]) -> Result<ActorsState, String> {
    let mut r = Reader::new(bytes);
    let v = r.u32()?;
    if v != GROUP_VERSION {
        return Err(format!("不支持的生物存档版本 {v}"));
    }
    let parts = [r.bytes()?, r.bytes()?, r.bytes()?];
    if !r.is_empty() {
        return Err("生物存档末尾有多余字节".into());
    }
    let keys = [ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN, ACTOR_CLOCK_DOMAIN];
    decode_group(template, |d| {
        keys.iter().position(|k| *k == d).map(|i| parts[i].to_vec())
    })
}
