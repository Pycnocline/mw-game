//! 物品和流体管线存档。分配状态前先核对段数、格内数量与剩余预算。
use crate::codec::{read_pos, write_pos};
use crate::flow::Flow;
use crate::system::{ChestEntry, FluidLinkEntry, ItemLinkEntry, TankEntry};
use mw_logistics::belt::{Line, LineState, Segment, SlotState};
use mw_logistics::client::{FluidLink, ItemLink};
use mw_logistics::fluid::{FluidLine, FluidLineState, FluidSegment};
use mw_logistics::store::ItemStore;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;
pub(crate) fn encode_links(
    w: &mut Writer,
    items: &[ItemLinkEntry],
    fluids: &[FluidLinkEntry],
    settled_ms: Option<u64>,
    flow: &Flow,
) {
    w.u32(items.len() as u32);
    for e in items {
        write_pos(w, e.src_pos);
        write_pos(w, e.dst_pos);
        w.u8(u8::from(e.fast)).u32(e.segs as u32);
        let st = e.capture_at(settled_ms);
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
    for (i, e) in fluids.iter().enumerate() {
        write_pos(w, e.src_pos);
        write_pos(w, e.dst_pos);
        w.u32(e.tier).u32(e.segs as u32);
        let st = flow.capture(i, e);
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

pub(crate) fn decode_links(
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
        if !super::valid_length(segs) || src_pos == dst_pos {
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
        if sl_len != segs {
            return Err("物品段数不一致".into());
        }
        let mut slots = Vec::with_capacity(sl_len);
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
        if slots
            .iter()
            .flatten()
            .any(|s| s.count == 0 || s.count > seg.packet || s.elapsed > seg.service_ms)
        {
            return Err("包内数量或行程非法".into());
        }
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
        if !super::valid_length(segs) || tier > 7 || src_pos == dst_pos {
            return Err("流体管线参数非法".into());
        }
        let src = tanks.get(&src_pos).ok_or("缺少源储罐")?.store.clone();
        let dst = tanks.get(&dst_pos).ok_or("缺少目标储罐")?.store.clone();
        let line_now = r.u64()?;
        let pending_ms = r.u64()?;
        let entry_budget = r.u32()?;
        let fluid = if r.u8()? != 0 { Some(r.u32()?) } else { None };
        let v_len = r.u32()? as usize;
        if v_len != segs || pending_ms >= 50 || entry_budget >= 20 {
            return Err("流体段数据非法".into());
        }
        let (mut volume, mut budget) = (Vec::with_capacity(v_len), Vec::with_capacity(v_len));
        for _ in 0..v_len {
            volume.push(r.u32()?);
            budget.push(r.u32()?);
        }
        if volume
            .iter()
            .any(|v| *v > FluidSegment::tier(tier).capacity_ml)
            || budget.iter().any(|v| *v >= 20)
            || fluid.is_some() != volume.iter().any(|v| *v > 0)
        {
            return Err("流体段容量、流量或介质错误".into());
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
