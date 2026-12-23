//! `base:drops` v2：掉落物按稳定键加完整附加数据编码，不依赖运行期物品编号。
//!
//! 布局：游戏毫秒 u64、地面高度 u32、默认堆叠上限 u32、累计生成 u64、累计拾取 u64、脏标记 u32、
//! 下一编号 u64、堆数 u32，每堆（位置 3×f32、速度 3×f32、物品键、件数 u32、年龄 f32、冷却 f32、编号 u64），
//! 待发事件数 u32，每个（物品名文本、件数 u32）。数据不同的堆各自成堆，读档不会合并。

use crate::wire::{floats, key, len, text, Reader};
use crate::{DropCollected, DropsSystem};
use mw_drops::{DropLocation, Drops, ItemDrop};
use mw_runtime::action::ResKey;

pub(crate) fn save(sys: &DropsSystem) -> Vec<u8> {
    encode(sys).expect("掉落物状态的字段长度均在写入时限定")
}

fn encode(sys: &DropsSystem) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    o.extend(sys.now_ms.to_le_bytes());
    mw_runtime::put(&mut o, sys.ground_y);
    o.extend(sys.max_stack.to_le_bytes());
    o.extend(sys.total_spawned.to_le_bytes());
    o.extend(sys.total_picked.to_le_bytes());
    o.extend(u32::from(sys.dirty).to_le_bytes());
    o.extend(sys.drops.next_id().to_le_bytes());
    o.extend(len(sys.drops.len())?);
    for d in sys.drops.iter() {
        let k = sys
            .key_of(d.item, sys.drops.data_of(d.id))
            .ok_or_else(|| format!("掉落物 {} 的物品 {} 不在物品表里", d.id, d.item))?;
        floats(&mut o, &d.pos);
        floats(&mut o, &d.vel);
        key(&mut o, &k)?;
        o.extend(d.count.to_le_bytes());
        o.extend(d.age.to_le_bytes());
        o.extend(d.delay.to_le_bytes());
        o.extend(d.id.to_le_bytes());
    }
    o.extend(len(sys.queued.len())?);
    for ev in &sys.queued {
        let k = sys
            .key_of(ev.item, 0)
            .ok_or_else(|| format!("待发事件的物品 {} 不在物品表里", ev.item))?;
        text(&mut o, &k.item, "物品名")?;
        o.extend(ev.count.to_le_bytes());
    }
    if sys.has_non_overworld_locs() {
        let entries: Vec<_> = sys
            .drops
            .iter()
            .filter(|d| !sys.drops.is_overworld(d.id))
            .map(|d| (d.id, sys.drops.location_of(d.id)))
            .collect();
        o.extend(len(entries.len())?);
        for (id, loc) in entries {
            o.extend(id.to_le_bytes());
            text(&mut o, &loc.dim, "维度标识")?;
            match loc.space {
                Some(space_id) => {
                    o.push(1);
                    o.extend(space_id.to_le_bytes());
                }
                None => o.push(0),
            }
            text(&mut o, &loc.frame, "参考系标识")?;
        }
    }
    Ok(o)
}

pub(crate) fn restore(
    template: &DropsSystem,
    bytes: &[u8],
    has_locs: bool,
) -> Result<DropsSystem, String> {
    let mut sys = DropsSystem {
        drops: Drops::new(),
        queued: Vec::new(),
        rev: 0,
        ..template.clone_config()
    };
    let mut r = Reader(bytes);
    sys.now_ms = r.u64()?;
    sys.ground_y = mw_runtime::take(&mut r.0).map_err(|e| e.to_string())?;
    sys.max_stack = r.u32()?;
    if sys.max_stack == 0 {
        return Err("掉落物存档堆叠上限不能为 0".into());
    }
    sys.total_spawned = r.u64()?;
    sys.total_picked = r.u64()?;
    sys.dirty = match r.u32()? {
        0 => false,
        1 => true,
        _ => return Err("掉落物存档脏标记非法".into()),
    };
    let next = r.u64()?;
    let n = r.u32()? as usize;
    if n > sys.drops.params.cap || n > r.0.len() / 50 {
        return Err("掉落物堆数超限或数据被截断".into());
    }
    let mut entries = Vec::with_capacity(n);
    for _ in 0..n {
        let (pos, vel) = (r.vec3()?, r.vec3()?);
        let k: ResKey = r.key()?;
        let (count, age, delay, id) = (r.u32()?, r.f32()?, r.f32()?, r.u64()?);
        let (item, data) = sys
            .stack_of(&k)
            .ok_or_else(|| format!("物品 {} 未在物品表登记", k.item))?;
        if age < 0.0 || age >= sys.drops.params.lifetime || delay < 0.0 {
            return Err("掉落物年龄或冷却非法".into());
        }
        let d = ItemDrop {
            id,
            pos,
            vel,
            item,
            count,
            age,
            delay,
        };
        entries.push((d, data));
    }
    sys.drops.load(entries, next).map_err(|e| e.to_string())?;
    let q = r.u32()? as usize;
    if q > r.0.len() / 6 {
        return Err("待发事件数超出剩余长度".into());
    }
    for _ in 0..q {
        let name = r.text()?;
        let count = r.u32()?;
        let (item, _) = sys
            .stack_of(&ResKey::plain(name))
            .ok_or_else(|| format!("物品 {name} 未在物品表登记"))?;
        sys.queued.push(DropCollected { item, count });
    }
    if has_locs {
        let mut seen = std::collections::BTreeSet::new();
        let m = r.u32()? as usize;
        if m > sys.drops.len() || m > r.0.len() / 16 {
            return Err("掉落物位置表计数超限或数据被截断".into());
        }
        for _ in 0..m {
            let id = r.u64()?;
            let dim = r.text()?.to_owned();
            let space = match r.u8()? {
                0 => None,
                1 => Some(r.u32()?),
                t => return Err(format!("非法空间标记 {t}")),
            };
            let frame = r.text()?.to_owned();
            if dim.is_empty() || frame.is_empty() || sys.drops.get(id).is_none() || !seen.insert(id)
            {
                return Err("掉落物位置表条目非法".into());
            }
            sys.drops
                .set_location(id, DropLocation::with_frame(dim, space, frame));
        }
    }
    r.finish()?;
    Ok(sys)
}
