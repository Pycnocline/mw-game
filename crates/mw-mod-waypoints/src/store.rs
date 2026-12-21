//! 路标域的二进制存档：玩家升序，路标按编号升序，读回时逐项校验。

use crate::system::{WaypointsSnapshot, BOOK_MAX, NAME_MAX};
use mw_items::tools_map_waypoints::{Waypoint, WaypointBook};
use mw_runtime::{Reader, Writer};

pub(crate) fn save(state: &WaypointsSnapshot) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(state.books.len() as u32);
    for (&player, book) in &state.books {
        w.u64(player)
            .u32(book.last_id())
            .u32(state.selected.get(&player).copied().unwrap_or(0))
            .u32(book.all().len() as u32);
        for p in book.all() {
            w.u32(p.id)
                .str(&p.name)
                .i32(p.pos.0)
                .i32(p.pos.1)
                .i32(p.pos.2)
                .u8(u8::from(p.beam) | (u8::from(p.team) << 1));
        }
    }
    w.finish()
}

pub(crate) fn load(bytes: &[u8]) -> Result<WaypointsSnapshot, String> {
    let mut r = Reader::new(bytes);
    let mut out = WaypointsSnapshot::default();
    let mut last_player = None;
    for _ in 0..r.u32()? {
        let player = r.u64()?;
        if last_player.is_some_and(|p| p >= player) {
            return Err("玩家顺序无效".into());
        }
        last_player = Some(player);
        let (last_id, selected, count) = (r.u32()?, r.u32()?, r.u32()? as usize);
        if count > BOOK_MAX {
            return Err("路标条数超限".into());
        }
        let mut list = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.u32()?;
            let name = r.str()?.to_string();
            let pos = (r.i32()?, r.i32()?, r.i32()?);
            let flags = r.u8()?;
            if flags > 3 || name.is_empty() || name.chars().count() > NAME_MAX {
                return Err("路标记录无效".into());
            }
            list.push(Waypoint {
                id,
                name,
                pos,
                beam: flags & 1 != 0,
                team: flags & 2 != 0,
            });
        }
        let book = WaypointBook::restore(list, last_id).ok_or("路标编号无效")?;
        if selected != 0 {
            book.get(selected).ok_or("指南针目标不存在")?;
            out.selected.insert(player, selected);
        }
        out.books.insert(player, book);
    }
    if !r.is_empty() {
        return Err("多余的路标数据".into());
    }
    Ok(out)
}
