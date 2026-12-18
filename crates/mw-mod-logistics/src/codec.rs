//! 物流系统状态（箱、罐、物品线、流体线与标签表）的二进制编解码。

use crate::system::{ChestEntry, FluidLinkEntry, ItemLinkEntry, LogisticsSystem, TankEntry};
use mw_logistics::belt::{Line, LineState, Segment, SlotState};
use mw_logistics::client::{FluidLink, ItemLink};
use mw_logistics::fluid::{FluidLine, FluidLineState, FluidSegment};
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::tag_codec::{decode_looks, decode_tags, encode_looks, encode_tags};
use mw_logistics::{FluidId, ItemId, Stack};
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn write_pos(w: &mut Writer, p: BlockPos) {
    w.u32(p.x as u32).u32(p.y as u32).u32(p.z as u32);
}

fn read_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
    Ok(BlockPos::new(
        r.u32()? as i32,
        r.u32()? as i32,
        r.u32()? as i32,
    ))
}

pub(crate) fn encode_system(s: &LogisticsSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(s.now_ms);
    w.u32(s.chests.len() as u32);
    for (&pos, entry) in &s.chests {
        write_pos(&mut w, pos);
        let guard = entry.store.read().unwrap_or_else(|e| e.into_inner());
        let slots = guard.slots();
        w.u32(slots.len() as u32).u32(entry.stack_limit);
        for slot in slots {
            match slot {
                Some(st) => {
                    w.u8(1).u32(st.item).u32(st.count);
                }
                None => {
                    w.u8(0);
                }
            }
        }
    }
    w.u32(s.tanks.len() as u32);
    for (&pos, entry) in &s.tanks {
        write_pos(&mut w, pos);
        let guard = entry.store.read().unwrap_or_else(|e| e.into_inner());
        w.u32(guard.capacity());
        match guard.contents() {
            Some((f, a)) => {
                w.u8(1).u32(f).u32(a);
            }
            None => {
                w.u8(0);
            }
        }
    }
    encode_links(&mut w, &s.item_links, &s.fluid_links);
    w.bytes(&encode_tags(&s.tags))
        .bytes(&encode_looks(&s.looks));
    w.finish()
}

fn encode_links(w: &mut Writer, items: &[ItemLinkEntry], fluids: &[FluidLinkEntry]) {
    w.u32(items.len() as u32);
    for e in items {
        write_pos(w, e.src_pos);
        write_pos(w, e.dst_pos);
        w.u8(u8::from(e.fast)).u32(e.segs as u32);
        let st = e.link.line.capture();
        w.u64(st.now_ms).u32(st.whitelist.len() as u32);
        for item in st.whitelist {
            w.u32(item);
        }
        w.u32(st.slots.len() as u32);
        for slot in st.slots {
            match slot {
                Some(sl) => {
                    w.u8(1).u32(sl.item).u32(sl.count).u32(sl.elapsed);
                }
                None => {
                    w.u8(0);
                }
            }
        }
    }
    w.u32(fluids.len() as u32);
    for e in fluids {
        write_pos(w, e.src_pos);
        write_pos(w, e.dst_pos);
        w.u32(e.tier).u32(e.segs as u32);
        let st = e.link.line.capture();
        w.u64(st.now_ms).u64(st.pending_ms).u32(st.entry_budget);
        match st.fluid {
            Some(f) => {
                w.u8(1).u32(f);
            }
            None => {
                w.u8(0);
            }
        }
        w.u32(st.volume.len() as u32);
        for (vol, bud) in st.volume.into_iter().zip(st.budget) {
            w.u32(vol).u32(bud);
        }
    }
}

pub(crate) fn decode_system(bytes: &[u8]) -> Result<LogisticsSystem, String> {
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let c_len = r.u32()? as usize;
    let mut chests = BTreeMap::new();
    for _ in 0..c_len {
        let pos = read_pos(&mut r)?;
        let slots = r.u32()? as usize;
        let limit = r.u32()?;
        if slots == 0 || limit == 0 {
            return Err("箱子参数非法".into());
        }
        let mut chest = Chest::new(slots, limit);
        for i in 0..slots {
            if r.u8()? != 0 {
                let item: ItemId = r.u32()?;
                let count = r.u32()?;
                chest.set_slot(i, Some(Stack { item, count }));
            }
        }
        chests.insert(
            pos,
            ChestEntry {
                stack_limit: limit,
                store: Arc::new(RwLock::new(chest)),
            },
        );
    }
    let t_len = r.u32()? as usize;
    let mut tanks = BTreeMap::new();
    for _ in 0..t_len {
        let pos = read_pos(&mut r)?;
        let cap = r.u32()?;
        if cap == 0 {
            return Err("储罐容量必须大于零".into());
        }
        let mut tank = Tank::new(cap);
        if r.u8()? != 0 {
            let f: FluidId = r.u32()?;
            tank.restore(Some((f, r.u32()?)));
        }
        tanks.insert(
            pos,
            TankEntry {
                store: Arc::new(RwLock::new(tank)),
            },
        );
    }
    let (item_links, fluid_links) = decode_links(&mut r, &chests, &tanks)?;
    let tags = decode_tags(r.bytes()?)?;
    let looks = decode_looks(r.bytes()?)?;
    if !r.is_empty() {
        return Err("物流存档存在多余字节".into());
    }
    Ok(LogisticsSystem {
        now_ms,
        chests,
        tanks,
        item_links,
        fluid_links,
        tags,
        looks,
    })
}

fn decode_links(
    r: &mut Reader<'_>,
    chests: &BTreeMap<BlockPos, ChestEntry>,
    tanks: &BTreeMap<BlockPos, TankEntry>,
) -> Result<(Vec<ItemLinkEntry>, Vec<FluidLinkEntry>), String> {
    let i_len = r.u32()? as usize;
    let mut item_links = Vec::with_capacity(i_len.min(1024));
    for _ in 0..i_len {
        let (src_pos, dst_pos) = (read_pos(r)?, read_pos(r)?);
        let fast = r.u8()? != 0;
        let segs = r.u32()? as usize;
        if segs == 0 || src_pos == dst_pos {
            return Err("物品管线参数非法".into());
        }
        let src = chests.get(&src_pos).ok_or("缺少源箱子")?.store.clone()
            as mw_logistics::client::Shared<dyn ItemStore>;
        let dst = chests.get(&dst_pos).ok_or("缺少目标箱子")?.store.clone()
            as mw_logistics::client::Shared<dyn ItemStore>;
        let line_now = r.u64()?;
        let wl_len = r.u32()? as usize;
        let mut whitelist = Vec::with_capacity(wl_len.min(256));
        for _ in 0..wl_len {
            whitelist.push(r.u32()?);
        }
        let sl_len = r.u32()? as usize;
        let mut slots = Vec::with_capacity(sl_len.min(1024));
        for _ in 0..sl_len {
            if r.u8()? != 0 {
                slots.push(Some(SlotState {
                    item: r.u32()?,
                    count: r.u32()?,
                    elapsed: r.u32()?,
                }));
            } else {
                slots.push(None);
            }
        }
        let seg = if fast { Segment::FAST } else { Segment::NORMAL };
        let mut line = Line::new(vec![seg; segs]);
        line.restore(LineState {
            whitelist,
            slots,
            now_ms: line_now,
        })
        .map_err(str::to_string)?;
        item_links.push(ItemLinkEntry {
            src_pos,
            dst_pos,
            fast,
            segs,
            link: ItemLink {
                line,
                pump: None,
                motor: None,
                src,
                dst,
            },
        });
    }
    let f_len = r.u32()? as usize;
    let mut fluid_links = Vec::with_capacity(f_len.min(1024));
    for _ in 0..f_len {
        let (src_pos, dst_pos) = (read_pos(r)?, read_pos(r)?);
        let tier = r.u32()?;
        let segs = r.u32()? as usize;
        if segs == 0 || src_pos == dst_pos {
            return Err("流体管线参数非法".into());
        }
        let src = tanks.get(&src_pos).ok_or("缺少源储罐")?.store.clone();
        let dst = tanks.get(&dst_pos).ok_or("缺少目标储罐")?.store.clone();
        let line_now = r.u64()?;
        let pending_ms = r.u64()?;
        let entry_budget = r.u32()?;
        let fluid = if r.u8()? != 0 { Some(r.u32()?) } else { None };
        let v_len = r.u32()? as usize;
        let (mut volume, mut budget) = (Vec::with_capacity(v_len), Vec::with_capacity(v_len));
        for _ in 0..v_len {
            volume.push(r.u32()?);
            budget.push(r.u32()?);
        }
        let mut line = FluidLine::new(vec![FluidSegment::tier(tier); segs]);
        line.restore(FluidLineState {
            volume,
            budget,
            entry_budget,
            fluid,
            pending_ms,
            now_ms: line_now,
        })
        .map_err(str::to_string)?;
        fluid_links.push(FluidLinkEntry {
            src_pos,
            dst_pos,
            tier,
            segs,
            link: FluidLink { line, src, dst },
        });
    }
    Ok((item_links, fluid_links))
}
