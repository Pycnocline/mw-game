//! 路标域的二进制存档：玩家升序，路标按编号升序，家按（玩家，维度）升序，读回时逐项校验。

use crate::state::{Meta, WaypointsSnapshot};
use crate::{BOOK_MAX, DIM_MAX, HOME_MAX, NAME_MAX};
use mw_items::tools_map_waypoints::{Waypoint, WaypointBook};
use mw_items::tools_map_waypoints_later::WpColor;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

pub(crate) fn save(state: &WaypointsSnapshot) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(state.books.len() as u32);
    for (&player, book) in &state.books {
        w.u64(player)
            .u32(book.last_id())
            .u32(state.selected.get(&player).copied().unwrap_or(0))
            .u32(book.all().len() as u32);
        for p in book.all() {
            let m = &state.meta[&player][&p.id];
            let flags = u8::from(p.beam)
                | (u8::from(p.team) << 1)
                | (u8::from(m.enabled) << 2)
                | (u8::from(m.death) << 3);
            w.u32(p.id)
                .str(&p.name)
                .i32(p.pos.0)
                .i32(p.pos.1)
                .i32(p.pos.2)
                .u8(flags)
                .str(&m.dim)
                .u8(m.color.index())
                .u32(u32::from(m.icon));
        }
    }
    w.u32(state.homes.len() as u32);
    for ((player, dim), h) in &state.homes {
        w.u64(*player).str(dim).i32(h.0).i32(h.1).i32(h.2);
    }
    w.finish()
}

fn dim_ok(dim: &str) -> bool {
    !dim.is_empty() && dim.chars().count() <= DIM_MAX && !dim.contains(char::is_whitespace)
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
        let mut metas = BTreeMap::new();
        for _ in 0..count {
            let id = r.u32()?;
            let name = r.str()?.to_string();
            let pos = (r.i32()?, r.i32()?, r.i32()?);
            let flags = r.u8()?;
            let dim = r.str()?.to_string();
            let (color, icon) = (WpColor::from_index(r.u8()?), r.u32()?);
            let color = color.ok_or("路标颜色无效")?;
            let icon = u16::try_from(icon).map_err(|_| "路标图标无效")?;
            if flags > 15 || name.is_empty() || name.chars().count() > NAME_MAX || !dim_ok(&dim) {
                return Err("路标记录无效".into());
            }
            list.push(Waypoint {
                id,
                name,
                pos,
                beam: flags & 1 != 0,
                team: flags & 2 != 0,
            });
            metas.insert(
                id,
                Meta {
                    dim,
                    enabled: flags & 4 != 0,
                    color,
                    icon,
                    death: flags & 8 != 0,
                },
            );
        }
        let book = WaypointBook::restore(list, last_id).ok_or("路标编号无效")?;
        if selected != 0 {
            book.get(selected).ok_or("指南针目标不存在")?;
            out.selected.insert(player, selected);
        }
        out.books.insert(player, book);
        out.meta.insert(player, metas);
    }
    let homes = r.u32()? as usize;
    let mut last_key: Option<(u64, String)> = None;
    for _ in 0..homes {
        let key = (r.u64()?, r.str()?.to_string());
        if !dim_ok(&key.1) || last_key.as_ref().is_some_and(|k| *k >= key) {
            return Err("家记录无效".into());
        }
        let pos = (r.i32()?, r.i32()?, r.i32()?);
        last_key = Some(key.clone());
        out.homes.insert(key, pos);
    }
    if out
        .homes
        .keys()
        .fold(BTreeMap::new(), |mut m, k| {
            *m.entry(k.0).or_insert(0usize) += 1;
            m
        })
        .values()
        .any(|&n| n > HOME_MAX)
    {
        return Err("家条数超限".into());
    }
    if !r.is_empty() {
        return Err("多余的路标数据".into());
    }
    Ok(out)
}
