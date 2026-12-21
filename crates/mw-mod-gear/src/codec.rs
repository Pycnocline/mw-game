//! 装备、背包与照明系统二进制存档编码与解码。

use crate::system::{GearSystem, LampEntry, ToolEvent};
use mw_gear::{builtin, ToolState};
use mw_runtime::{Reader, Writer};
use mw_wear::{Bag, Cell, Darkness, Dir, Lamp, WearState};
use std::collections::BTreeMap;

fn dir_to_code(dir: Dir) -> u32 {
    match dir {
        Dir::East => 0,
        Dir::West => 1,
        Dir::Up => 2,
        Dir::Down => 3,
        Dir::North => 4,
        Dir::South => 5,
    }
}

fn code_to_dir(code: u32) -> Result<Dir, String> {
    match code {
        0 => Ok(Dir::East),
        1 => Ok(Dir::West),
        2 => Ok(Dir::Up),
        3 => Ok(Dir::Down),
        4 => Ok(Dir::North),
        5 => Ok(Dir::South),
        _ => Err(format!("灯具朝向编号非法：{code}")),
    }
}

pub(crate) fn save_state(sys: &GearSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .bytes(&sys.darkness.encode())
        .u32(u32::from(sys.dirty));

    w.u32(sys.tools.len() as u32);
    for (&id, tool) in &sys.tools {
        w.u32(id).bytes(&tool.to_bytes());
    }

    w.u32(sys.bags.len() as u32);
    for (&id, bag) in &sys.bags {
        w.u32(id).bytes(&bag.encode());
    }

    w.u32(sys.lamps.len() as u32);
    for (&id, entry) in &sys.lamps {
        w.u32(id)
            .bytes(&entry.lamp.encode())
            .u32(entry.origin.x as u32)
            .u32(entry.origin.y as u32)
            .u32(entry.origin.z as u32)
            .u32(dir_to_code(entry.facing))
            .u64(entry.on_ms);
    }

    w.u32(sys.queued.len() as u32);
    for ev in &sys.queued {
        w.u32(ev.tool_id)
            .u32(u32::from(ev.broken))
            .u32(ev.remaining);
    }
    crate::codec_ext::write(sys, &mut w);
    crate::later::write(&sys.later, &sys.table, &mut w);
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<GearSystem, String> {
    if version != expected_version {
        return Err(format!("不支持的装备系统版本 {version}"));
    }
    let table = builtin().map_err(|e| format!("内建材料表异常：{e:?}"))?;
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let darkness = Darkness::decode(r.bytes()?)?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("装备存档脏标记非法".into());
    }

    let t_len = r.u32()? as usize;
    let mut tools = BTreeMap::new();
    for _ in 0..t_len {
        let id = r.u32()?;
        let tool = ToolState::from_bytes(r.bytes()?).ok_or("工具存档字节非法")?;
        if tool.parts.stats(&table).is_none() {
            return Err("工具存档包含无效材料部件".into());
        }
        tools.insert(id, tool);
    }

    let b_len = r.u32()? as usize;
    let mut bags = BTreeMap::new();
    for _ in 0..b_len {
        let id = r.u32()?;
        bags.insert(id, Bag::decode(r.bytes()?)?);
    }

    let l_len = r.u32()? as usize;
    let mut lamps = BTreeMap::new();
    for _ in 0..l_len {
        let id = r.u32()?;
        let lamp = Lamp::decode(r.bytes()?)?;
        let origin = Cell {
            x: r.u32()? as i32,
            y: r.u32()? as i32,
            z: r.u32()? as i32,
        };
        let facing = code_to_dir(r.u32()?)?;
        let on_ms = r.u64()?;
        lamps.insert(
            id,
            LampEntry {
                lamp,
                origin,
                facing,
                on_ms,
            },
        );
    }

    let q_len = r.u32()? as usize;
    let mut queued = Vec::with_capacity(q_len.min(128));
    for _ in 0..q_len {
        let tool_id = r.u32()?;
        let bflag = r.u32()?;
        if bflag > 1 {
            return Err("工具事件损坏标志非法".into());
        }
        let remaining = r.u32()?;
        queued.push(ToolEvent {
            tool_id,
            broken: bflag == 1,
            remaining,
        });
    }
    let ext = crate::codec_ext::read(&mut r, &tools)?;
    let later = crate::later::read(&mut r, &table)?;
    if !r.is_empty() {
        return Err("装备存档存在多余字节".into());
    }

    Ok(GearSystem {
        now_ms,
        table,
        darkness,
        tools,
        bags,
        lamps,
        dirty: dirty_flag == 1,
        queued,
        extras: ext.extras,
        loadout: ext.loadout,
        kits: ext.kits,
        dummies: ext.dummies,
        later,
    })
}
