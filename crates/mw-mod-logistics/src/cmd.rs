//! 物流命令解析与执行：先校验坐标、存在性和数量约束，再修改状态。

use crate::system::{ChestEntry, FluidLinkEntry, ItemLinkEntry, LogisticsSystem, TankEntry};
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::Stack;
use mw_world::BlockPos;
use std::str::FromStr;
use std::sync::{Arc, RwLock};

fn next_num<T: FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn next_pos(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<BlockPos, String> {
    Ok(BlockPos::new(
        next_num(parts, "x")?,
        next_num(parts, "y")?,
        next_num(parts, "z")?,
    ))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

impl LogisticsSystem {
    pub(crate) fn exec_cmd(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "物流命令须为 UTF-8")?;
        let mut parts = text.split_ascii_whitespace();
        let op = parts.next().ok_or("物流命令不能为空")?;
        match op {
            "chest_add" => {
                let pos = next_pos(&mut parts)?;
                let slots: usize = next_num(&mut parts, "slots")?;
                let limit: u32 = next_num(&mut parts, "limit")?;
                ensure_end(&mut parts)?;
                if !super::valid_chest(slots, limit)
                    || self.chests.contains_key(&pos)
                    || self.tanks.contains_key(&pos)
                {
                    return Err("箱子参数非法或该格已存在箱子".into());
                }
                self.changes.chests.insert(pos);
                self.chests.insert(
                    pos,
                    ChestEntry {
                        stack_limit: limit,
                        store: Arc::new(RwLock::new(Chest::new(slots, limit))),
                    },
                );
                Ok(Vec::new())
            }
            "chest_put" => {
                let pos = next_pos(&mut parts)?;
                let item: u32 = next_num(&mut parts, "item_id")?;
                let count: u32 = next_num(&mut parts, "count")?;
                ensure_end(&mut parts)?;
                let c = self.chests.get(&pos).ok_or("该格没有箱子")?;
                let accepted = c
                    .store
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .give(Stack { item, count });
                if accepted > 0 {
                    self.changes.chests.insert(pos);
                    self.schedule.put(pos);
                }
                Ok(accepted.to_le_bytes().to_vec())
            }
            "tank_add" => {
                let pos = next_pos(&mut parts)?;
                let cap: u32 = next_num(&mut parts, "cap_ml")?;
                ensure_end(&mut parts)?;
                if cap == 0 || self.tanks.contains_key(&pos) || self.chests.contains_key(&pos) {
                    return Err("储罐容量非法或该格已存在储罐".into());
                }
                self.changes.tanks.insert(pos);
                self.tanks.insert(
                    pos,
                    TankEntry {
                        store: Arc::new(RwLock::new(Tank::new(cap))),
                    },
                );
                Ok(Vec::new())
            }
            "tank_fill" => {
                let pos = next_pos(&mut parts)?;
                let fluid: u32 = next_num(&mut parts, "fluid_id")?;
                let ml: u32 = next_num(&mut parts, "ml")?;
                ensure_end(&mut parts)?;
                let t = self.tanks.get(&pos).ok_or("该格没有储罐")?;
                let filled = t
                    .store
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .fill(fluid, ml)
                    .map_err(|e| format!("注入液体失败：{e:?}"))?;
                self.changes.tanks.insert(pos);
                self.fluid_running |= filled > 0 && self.fluid_sources.contains(&pos);
                Ok(filled.to_le_bytes().to_vec())
            }
            "link_item" | "link_belt" => self.exec_link_item(now_ms, &mut parts),
            "link_fluid" => self.exec_link_fluid(now_ms, &mut parts),
            "unlink_item" | "unlink_fluid" => {
                let src = next_pos(&mut parts)?;
                let dst = next_pos(&mut parts)?;
                ensure_end(&mut parts)?;
                self.unlink(src, dst, op == "unlink_item")
            }
            "tag_set" => {
                let pos = next_pos(&mut parts)?;
                let tag: u16 = next_num(&mut parts, "tag")?;
                ensure_end(&mut parts)?;
                if tag == 0 {
                    return Err("标签编号不能为零".into());
                }
                self.tags.set(pos, tag);
                Ok(Vec::new())
            }
            "tag_clear" => {
                let pos = next_pos(&mut parts)?;
                ensure_end(&mut parts)?;
                self.tags.remove(pos);
                Ok(Vec::new())
            }
            _ => Err(format!("未知物流命令：{op}")),
        }
    }

    fn exec_link_item(
        &mut self,
        now_ms: u64,
        parts: &mut std::str::SplitAsciiWhitespace<'_>,
    ) -> Result<Vec<u8>, String> {
        let src_pos = next_pos(parts)?;
        let dst_pos = next_pos(parts)?;
        let segs: usize = next_num(parts, "segs")?;
        let fast_flag: u8 = next_num(parts, "fast")?;
        ensure_end(parts)?;
        if src_pos == dst_pos || !super::valid_length(segs) || fast_flag > 1 {
            return Err("物品管线端格或段数非法".into());
        }
        let src =
            self.chests.get(&src_pos).ok_or("缺少源箱子")?.store.clone() as Shared<dyn ItemStore>;
        let dst = self
            .chests
            .get(&dst_pos)
            .ok_or("缺少目标箱子")?
            .store
            .clone() as Shared<dyn ItemStore>;
        let fast = fast_flag == 1;
        let seg = if fast { Segment::FAST } else { Segment::NORMAL };
        let mut line = Line::new(vec![seg; segs]);
        if now_ms > 0 {
            let mut state = line.capture();
            state.now_ms = now_ms;
            line.restore(state)?;
        }
        self.changes.lines.insert(self.item_links.len());
        self.item_links.push(ItemLinkEntry {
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
        Ok((self.item_links.len() as u32).to_le_bytes().to_vec())
    }

    fn exec_link_fluid(
        &mut self,
        now_ms: u64,
        parts: &mut std::str::SplitAsciiWhitespace<'_>,
    ) -> Result<Vec<u8>, String> {
        let src_pos = next_pos(parts)?;
        let dst_pos = next_pos(parts)?;
        let segs: usize = next_num(parts, "segs")?;
        let tier: u32 = next_num(parts, "tier")?;
        ensure_end(parts)?;
        if src_pos == dst_pos || !super::valid_length(segs) || tier > 7 {
            return Err("流体管线端格或段数非法".into());
        }
        let src = self.tanks.get(&src_pos).ok_or("缺少源储罐")?.store.clone();
        let dst = self
            .tanks
            .get(&dst_pos)
            .ok_or("缺少目标储罐")?
            .store
            .clone();
        let mut line = FluidLine::new(vec![FluidSegment::tier(tier); segs]);
        if now_ms > 0 {
            let mut state = line.capture();
            state.now_ms = now_ms;
            line.restore(state)?;
        }
        self.fluid_sources.insert(src_pos);
        self.fluid_running |= src.read().unwrap_or_else(|e| e.into_inner()).amount() > 0;
        self.fluid_links.push(FluidLinkEntry {
            src_pos,
            dst_pos,
            tier,
            segs,
            link: FluidLink { line, src, dst },
        });
        Ok((self.fluid_links.len() as u32).to_le_bytes().to_vec())
    }
}
