//! 看得见的其他玩家手里拿着什么。只在变化时（和隔一阵补发时）随在场回执下发。
use crate::{
    codec::{bytes, put, Input},
    WireError,
    WireError::BadRun,
    MAX_VISIBLE_PLAYERS,
};

/// 物品名的长度上限。
const MAX_KEY: usize = 64;

/// 完整名单：玩家号升序和手里物品的注册名。空手的人不在里面。
pub type HeldList = Vec<(u64, String)>;

pub(crate) fn write(out: &mut Vec<u8>, held: Option<&HeldList>) -> Result<(), WireError> {
    out.push(u8::from(held.is_some()));
    let Some(list) = held else { return Ok(()) };
    if list.len() > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    put(out, list.len() as u64);
    let mut previous = 0;
    for (id, key) in list {
        if *id <= previous || key.is_empty() || key.len() > MAX_KEY {
            return Err(BadRun);
        }
        previous = *id;
        put(out, *id);
        bytes(out, key.as_bytes());
    }
    Ok(())
}

pub(crate) fn read(input: &mut Input<'_>) -> Result<Option<HeldList>, WireError> {
    match input.byte()? {
        0 => return Ok(None),
        1 => {}
        _ => return Err(BadRun),
    }
    let count = input.small()? as usize;
    if count > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    let mut list = Vec::with_capacity(count);
    let mut previous = 0;
    for _ in 0..count {
        previous = input.next_rev(previous)?;
        let key = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
        if key.is_empty() || key.len() > MAX_KEY {
            return Err(BadRun);
        }
        list.push((previous, key.to_owned()));
    }
    Ok(Some(list))
}
