//! 后期工具组的存档编码，接在装备存档之后。

use super::tools_state::{chest_universe, LaterEntry, ToolsLater};
use mw_gear::tools_modular_tools_later::{LaterShape, Melee};
use mw_gear::{MaterialTable, Pool, ToolState};
use mw_runtime::{Reader, Writer};

const MELEE: [Melee; 3] = [Melee::Sword, Melee::Spear, Melee::Cleaver];

fn shape_tag(s: LaterShape) -> u32 {
    LaterShape::ALL.iter().position(|x| *x == s).unwrap_or(0) as u32
}

fn materials(table: &MaterialTable) -> Vec<String> {
    table.iter().map(|m| m.key.clone()).collect()
}

pub(crate) fn write(t: &ToolsLater, table: &MaterialTable, w: &mut Writer) {
    w.u32(t.tools.len() as u32);
    for (&id, e) in &t.tools {
        w.u32(id).u32(shape_tag(e.shape)).bytes(&e.state.to_bytes());
    }
    let molds: Vec<LaterShape> = LaterShape::ALL
        .into_iter()
        .filter(|s| t.molds.has(*s))
        .collect();
    w.u32(molds.len() as u32);
    for s in molds {
        w.u32(shape_tag(s));
    }
    let pool: Vec<(String, u32)> = materials(table)
        .into_iter()
        .map(|k| {
            let n = t.pool.micro(&k);
            (k, n)
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    w.u32(pool.len() as u32);
    for (k, n) in pool {
        w.str(&k).u32(n);
    }
    let shards: Vec<(String, u32)> = materials(table)
        .into_iter()
        .map(|k| {
            let n = t.shards.count(&k);
            (k, n)
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    w.u32(shards.len() as u32);
    for (k, n) in shards {
        w.str(&k).u32(n);
    }
    // 近战位：0 空位，否则下标加 1。
    let held = t.melee.held().map_or(0, |m| {
        1 + MELEE.iter().position(|x| *x == m).unwrap_or(0) as u32
    });
    w.u32(held);
    let expected = chest_universe();
    let missing = t.chest.missing(&expected);
    let have: Vec<&String> = expected
        .iter()
        .filter(|id| !missing.contains(&id.as_str()))
        .collect();
    w.u32(have.len() as u32);
    for id in have {
        w.str(id);
    }
}

pub(crate) fn read(r: &mut Reader<'_>, table: &MaterialTable) -> Result<ToolsLater, String> {
    let mut t = ToolsLater::default();
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let shape = *LaterShape::ALL
            .get(r.u32()? as usize)
            .ok_or("后期工具形状非法")?;
        let state = ToolState::from_bytes(r.bytes()?).ok_or("损坏的后期工具记录")?;
        let stats = state.parts.stats(table).ok_or("后期工具材料无效")?;
        if state.wear > stats.durability {
            return Err("后期工具磨损超过耐久".into());
        }
        if t.tools.insert(id, LaterEntry { shape, state }).is_some() {
            return Err("后期工具编号重复".into());
        }
    }
    for _ in 0..r.u32()? {
        let s = *LaterShape::ALL
            .get(r.u32()? as usize)
            .ok_or("铸模记录非法")?;
        t.molds.press(s, true).map_err(|_| "铸模记录非法")?;
    }
    let mut pool = Pool::new();
    for _ in 0..r.u32()? {
        let (k, n) = (r.str()?.to_string(), r.u32()?);
        if table.get(&k).is_none() || n == 0 || pool.micro(&k) != 0 {
            return Err("熔池记录无效".into());
        }
        pool.add_micro(&k, n);
    }
    t.pool = pool;
    for _ in 0..r.u32()? {
        let (k, n) = (r.str()?.to_string(), r.u32()?);
        if table.get(&k).is_none() || n == 0 || t.shards.count(&k) != 0 {
            return Err("碎片记录无效".into());
        }
        for _ in 0..n {
            t.shards.dismantle(&k, true).map_err(|_| "碎片记录无效")?;
        }
    }
    let held = r.u32()? as usize;
    if held > MELEE.len() {
        return Err("近战位记录非法".into());
    }
    if held > 0 {
        t.melee.equip(MELEE[held - 1]);
    }
    let universe = chest_universe();
    for _ in 0..r.u32()? {
        let id = r.str()?;
        if !universe.iter().any(|u| u == id) || !t.chest.insert(id) {
            return Err("样板箱记录无效".into());
        }
    }
    Ok(t)
}
