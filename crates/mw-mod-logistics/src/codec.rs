//! 物流系统状态（箱、罐、物品线、流体线与标签表）的二进制编解码。

use crate::system::{ChestEntry, LogisticsSystem, TankEntry};

use mw_logistics::store::{Chest, Tank};
use mw_logistics::tag_codec::{decode_looks, decode_tags, encode_looks, encode_tags};
use mw_logistics::{FluidId, ItemId, Stack};
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

pub(crate) fn write_pos(w: &mut Writer, p: BlockPos) {
    w.u32(p.x as u32).u32(p.y as u32).u32(p.z as u32);
}

pub(crate) fn read_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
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
    super::link_codec::encode_links(
        &mut w,
        &s.item_links,
        &s.fluid_links,
        s.schedule.settled_ms,
        &s.flow,
    );
    w.bytes(&encode_tags(&s.tags))
        .bytes(&encode_looks(&s.looks));
    w.finish()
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
        if !super::valid_chest(slots, limit) || chests.contains_key(&pos) {
            return Err("箱子参数非法".into());
        }
        let mut chest = Chest::new(slots, limit);
        for i in 0..slots {
            if r.u8()? != 0 {
                let item: ItemId = r.u32()?;
                let count = r.u32()?;
                if count == 0 || chest.set_slot(i, Some(Stack { item, count })).is_some() {
                    return Err("物品格数量非法".into());
                }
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
        if cap == 0 || tanks.contains_key(&pos) {
            return Err("储罐容量必须大于零".into());
        }
        let mut tank = Tank::new(cap);
        if r.u8()? != 0 {
            let f: FluidId = r.u32()?;
            let amount = r.u32()?;
            if amount == 0 || amount > cap {
                return Err("储罐存量非法".into());
            }
            tank.restore(Some((f, amount)));
        }
        tanks.insert(
            pos,
            TankEntry {
                store: Arc::new(RwLock::new(tank)),
            },
        );
    }
    let (item_links, fluid_links) = super::link_codec::decode_links(&mut r, &chests, &tanks)?;
    let tags = decode_tags(r.bytes()?)?;
    let looks = decode_looks(r.bytes()?)?;
    if !r.is_empty() {
        return Err("物流存档存在多余字节".into());
    }
    let mut system = LogisticsSystem {
        now_ms,
        chests,
        tanks,
        item_links,
        fluid_links,
        tags,
        looks,
        ..LogisticsSystem::empty()
    };
    system.rebuild_fluid_index();
    Ok(system)
}
