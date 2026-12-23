//! 世界掉落物系统二进制存档编码与解码。

use crate::codec_keyed as keyed;
use crate::system::DropsSystem;
use crate::DropCollected;
use mw_drops::Drops;
use mw_runtime::{Reader, Writer};

pub(crate) fn save_state(sys: &DropsSystem) -> Vec<u8> {
    if sys.items.is_some() {
        return keyed::save(sys);
    }
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .u32(sys.ground_y as u32)
        .u32(sys.max_stack)
        .u64(sys.total_spawned)
        .u64(sys.total_picked)
        .u32(u32::from(sys.dirty))
        .bytes(&sys.drops.to_bytes())
        .u32(sys.queued.len() as u32);
    for ev in &sys.queued {
        w.u32(ev.item).u32(ev.count);
    }
    w.finish()
}

/// 带物品表的系统存 v2（稳定键）或 v3（含空间归属表），读档也认 v1（旧数字编号）；未接物品表只认 v1。
pub(crate) const KEYED_VERSION: u32 = 2;
/// 在 v2 基础上追加非普通世界掉落物的 `(id, dim, space, frame)` 表。
pub(crate) const KEYED_LOC_VERSION: u32 = 3;

pub(crate) fn restore_state(
    template: &DropsSystem,
    version: u32,
    bytes: &[u8],
) -> Result<DropsSystem, String> {
    match version {
        1 => {}
        KEYED_VERSION if template.items.is_some() => return keyed::restore(template, bytes, false),
        KEYED_LOC_VERSION if template.items.is_some() => {
            return keyed::restore(template, bytes, true)
        }
        _ => return Err(format!("不支持的掉落物系统版本 {version}")),
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let ground_y = r.u32()? as i32;
    let max_stack = r.u32()?;
    if max_stack == 0 {
        return Err("掉落物存档堆叠上限不能为 0".into());
    }
    let total_spawned = r.u64()?;
    let total_picked = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("掉落物存档脏标记非法".into());
    }
    let mut drops = Drops::new();
    drops
        .restore(r.bytes()?)
        .map_err(|e| format!("掉落物状态解码失败：{e}"))?;
    let q_len = r.u32()? as usize;
    let mut queued = Vec::with_capacity(q_len.min(256));
    for _ in 0..q_len {
        let item = r.u32()?;
        let count = r.u32()?;
        queued.push(DropCollected { item, count });
    }
    if !r.is_empty() {
        return Err("掉落物存档存在多余字节".into());
    }
    Ok(DropsSystem {
        now_ms,
        ground_y,
        max_stack,
        total_spawned,
        total_picked,
        dirty: dirty_flag == 1,
        drops,
        queued,
        items: template.items.clone(),
        field: template.field.clone(),
        space_resolver: template.space_resolver.clone(),
        sim_gate: template.sim_gate.clone(),
        fixed: template.fixed,
        rev: 0,
    })
}
