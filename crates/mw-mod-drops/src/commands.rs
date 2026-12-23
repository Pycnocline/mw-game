//! 世界掉落物运行时命令解析与执行。

use crate::system::DropsSystem;
use crate::{DropCollected, DropsStage};

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

fn mm_to_m(mm: i32) -> f32 {
    mm as f32 / 1000.0
}

fn parse_pos(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<[f32; 3], String> {
    Ok([
        mm_to_m(next_num(parts, "x_mm")?),
        mm_to_m(next_num(parts, "y_mm")?),
        mm_to_m(next_num(parts, "z_mm")?),
    ])
}

fn parse_single(line: &str) -> Result<(&str, usize), String> {
    let mut parts = line.split_ascii_whitespace();
    let op = parts.next().ok_or("掉落物命令不能为空")?;
    let need = match op {
        "spawn" => {
            let _ = parse_pos(&mut parts)?;
            let _ = (
                next_num::<i32>(&mut parts, "vx_mm")?,
                next_num::<i32>(&mut parts, "vy_mm")?,
                next_num::<i32>(&mut parts, "vz_mm")?,
                next_num::<u32>(&mut parts, "item")?,
            );
            let count: u32 = next_num(&mut parts, "count")?;
            let _delay: u32 = next_num(&mut parts, "delay_ms")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("掉落物数量必须大于 0".into());
            }
            1
        }
        "spawn_in" => {
            let _ = parse_pos(&mut parts)?;
            let _ = (
                next_num::<i32>(&mut parts, "vx_mm")?,
                next_num::<i32>(&mut parts, "vy_mm")?,
                next_num::<i32>(&mut parts, "vz_mm")?,
                next_num::<u32>(&mut parts, "item")?,
            );
            let count: u32 = next_num(&mut parts, "count")?;
            let _delay: u32 = next_num(&mut parts, "delay_ms")?;
            let dim = parts.next().ok_or("参数 dim 缺失")?;
            let space_tag: u8 = next_num(&mut parts, "space_tag")?;
            match space_tag {
                0 => {}
                1 => {
                    let _: u32 = next_num(&mut parts, "space_id")?;
                }
                _ => return Err("参数 space_tag 非法".into()),
            }
            let frame = parts.next().ok_or("参数 frame 缺失")?;
            ensure_end(&mut parts)?;
            if count == 0 || dim.is_empty() || frame.is_empty() {
                return Err("掉落物数量或空间标识非法".into());
            }
            1
        }
        _ => return Ok((op, 0)),
    };
    Ok((op, need))
}

/// 预检单条或多行 `spawn`/`spawn_in` 命令（不修改任何状态）。
pub(crate) fn preflight_cmd(sys: &DropsSystem, payload: &[u8]) -> Result<(), String> {
    if payload.first() == Some(&1) {
        let stage = <DropsStage as mw_runtime::action::Stage>::decode(payload)?;
        return check_stage(sys, &stage);
    }
    let text = std::str::from_utf8(payload).map_err(|_| "掉落物命令须为 UTF-8")?;
    let mut need_piles = 0usize;
    let lines: Vec<&str> = text.split('\n').collect();
    for &line in &lines {
        let (op, need) = parse_single(line)?;
        if lines.len() > 1 && !matches!(op, "spawn" | "spawn_in") {
            return Err("多行掉落物命令仅支持 spawn 与 spawn_in".into());
        }
        need_piles = need_piles.saturating_add(need);
    }
    let room = sys.drops.params.cap.saturating_sub(sys.drops.len());
    if need_piles > room {
        return Err("掉落物生成失败或场内数量已达上限".into());
    }
    Ok(())
}

pub(crate) fn exec_cmd(
    sys: &mut DropsSystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "掉落物命令须为 UTF-8")?;
    if text.contains('\n') {
        preflight_cmd(sys, payload)?;
        let mut last = Vec::new();
        for line in text.split('\n') {
            last = exec_single(sys, now_ms, line)?;
        }
        return Ok(last);
    }
    exec_single(sys, now_ms, text)
}

fn exec_single(sys: &mut DropsSystem, now_ms: u64, text: &str) -> Result<Vec<u8>, String> {
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("掉落物命令不能为空")?;
    match op {
        "spawn" => {
            let pos = parse_pos(&mut parts)?;
            let vel = [
                mm_to_m(next_num(&mut parts, "vx_mm")?),
                mm_to_m(next_num(&mut parts, "vy_mm")?),
                mm_to_m(next_num(&mut parts, "vz_mm")?),
            ];
            let item: u32 = next_num(&mut parts, "item")?;
            let count: u32 = next_num(&mut parts, "count")?;
            let delay_ms: u32 = next_num(&mut parts, "delay_ms")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("掉落物数量必须大于 0".into());
            }
            if sys.drops.is_empty() {
                sys.now_ms = now_ms;
            }
            let id = sys
                .drops
                .spawn(pos, vel, item, count, delay_ms as f32 / 1000.0)
                .ok_or("掉落物生成失败或场内数量已达上限")?;
            sys.total_spawned += u64::from(count);
            sys.dirty = true;
            Ok(id.to_le_bytes().to_vec())
        }
        "spawn_in" => {
            let pos = parse_pos(&mut parts)?;
            let vel = [
                mm_to_m(next_num(&mut parts, "vx_mm")?),
                mm_to_m(next_num(&mut parts, "vy_mm")?),
                mm_to_m(next_num(&mut parts, "vz_mm")?),
            ];
            let item: u32 = next_num(&mut parts, "item")?;
            let count: u32 = next_num(&mut parts, "count")?;
            let delay_ms: u32 = next_num(&mut parts, "delay_ms")?;
            let dim = parts.next().ok_or("参数 dim 缺失")?;
            let space_tag: u8 = next_num(&mut parts, "space_tag")?;
            let space = match space_tag {
                0 => None,
                1 => Some(next_num::<u32>(&mut parts, "space_id")?),
                _ => return Err("参数 space_tag 非法".into()),
            };
            let frame = parts.next().ok_or("参数 frame 缺失")?;
            ensure_end(&mut parts)?;
            if count == 0 || dim.is_empty() || frame.is_empty() {
                return Err("掉落物数量或空间标识非法".into());
            }
            if sys.drops.is_empty() {
                sys.now_ms = now_ms;
            }
            let loc = mw_drops::DropLocation::with_frame(dim, space, frame);
            let id = sys
                .drops
                .spawn_with_in(loc, pos, vel, item, 0, count, delay_ms as f32 / 1000.0)
                .ok_or("掉落物生成失败或场内数量已达上限")?;
            sys.total_spawned += u64::from(count);
            sys.dirty = true;
            Ok(id.to_le_bytes().to_vec())
        }
        "move_loc" => {
            let id: u64 = next_num(&mut parts, "id")?;
            let pos = parse_pos(&mut parts)?;
            let vel = [
                mm_to_m(next_num(&mut parts, "vx_mm")?),
                mm_to_m(next_num(&mut parts, "vy_mm")?),
                mm_to_m(next_num(&mut parts, "vz_mm")?),
            ];
            let dim = parts.next().ok_or("参数 dim 缺失")?;
            let space_tag: u8 = next_num(&mut parts, "space_tag")?;
            let space = match space_tag {
                0 => None,
                1 => Some(next_num::<u32>(&mut parts, "space_id")?),
                _ => return Err("参数 space_tag 非法".into()),
            };
            let frame = parts.next().ok_or("参数 frame 缺失")?;
            ensure_end(&mut parts)?;
            if dim.is_empty() || frame.is_empty() {
                return Err("空间标识非法".into());
            }
            let loc = mw_drops::DropLocation::with_frame(dim, space, frame);
            if !sys.drops.transfer_to(id, loc, pos, vel) {
                return Err(format!("掉落物 {id} 不存在"));
            }
            sys.dirty = true;
            Ok(id.to_le_bytes().to_vec())
        }
        "scatter" => {
            let pos = parse_pos(&mut parts)?;
            let item: u32 = next_num(&mut parts, "item")?;
            let count: u32 = next_num(&mut parts, "count")?;
            let delay_ms: u32 = next_num(&mut parts, "delay_ms")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("撒落数量必须大于 0".into());
            }
            if count.div_ceil(sys.max_stack) as usize > sys.drops.params.cap {
                return Err("单次散落超出容量".into());
            }
            if sys.drops.is_empty() {
                sys.now_ms = now_ms;
            }
            sys.drops
                .scatter(pos, item, count, sys.max_stack, delay_ms as f32 / 1000.0);
            let spawned = count;
            if spawned > 0 {
                sys.total_spawned += u64::from(spawned);
                sys.dirty = true;
            }
            Ok(spawned.to_le_bytes().to_vec())
        }
        "collect" => {
            let pos = parse_pos(&mut parts)?;
            let max_take: u32 = next_num(&mut parts, "max_take")?;
            ensure_end(&mut parts)?;
            if max_take == 0 {
                return Err("拾取上限必须大于 0".into());
            }
            let mut remaining = max_take;
            let picked = sys.drops.collect(pos, 0.05, &mut |_, count| {
                let take = count.min(remaining);
                remaining -= take;
                count - take
            });
            let taken_total = max_take - remaining;
            if taken_total > 0 {
                sys.total_picked += u64::from(taken_total);
                sys.dirty = true;
            }
            for (item, count) in picked {
                sys.queued.push(DropCollected { item, count });
            }
            Ok(taken_total.to_le_bytes().to_vec())
        }
        _ => Err(format!("未知掉落物命令：{op}")),
    }
}

/// 提交前逐项核对差量，任何一项不成立都不改状态：取走的堆须存在且余量不大于现有件数，
/// 生成的物品须在物品表里，堆数不得超过剩余容量。
pub(crate) fn check_stage(sys: &DropsSystem, stage: &DropsStage) -> Result<(), String> {
    for (id, left) in stage.remaining() {
        let d = sys
            .drops
            .get(id)
            .ok_or_else(|| format!("掉落物 {id} 不存在"))?;
        if left > d.count {
            return Err(format!("掉落物 {id} 的余量 {left} 大于现有 {}", d.count));
        }
    }
    let room = sys.drops.params.cap.saturating_sub(sys.drops.len());
    if stage.piles() as usize > room {
        return Err("地面掉落已满".into());
    }
    for s in stage.spawns() {
        sys.stack_of(&s.key)
            .ok_or_else(|| format!("物品 {} 未登记", s.key.item))?;
    }
    Ok(())
}
