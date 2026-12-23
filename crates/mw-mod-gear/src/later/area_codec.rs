//! 区域建造器后期组的存档编码。

use super::area_state::{tier_key, AreaLater, Clip, MAX_CELLS, UPGRADES};
use crate::host::MachineSettings;
use mw_gear::tools_area_builder_later::undo::{Change, UndoLog, UNDO_DEPTH};
use mw_gear::tools_area_builder_later::{Builder, Cell, Tier};
use mw_runtime::coord;
use mw_runtime::{Reader, Writer};

fn put_cell(w: &mut Writer, c: Cell) {
    w.u32(c[0] as u32).u32(c[1] as u32).u32(c[2] as u32);
}

fn get_cell(r: &mut Reader<'_>) -> Result<Cell, String> {
    Ok([
        coord(r.u32()? as i32),
        coord(r.u32()? as i32),
        coord(r.u32()? as i32),
    ])
}

pub(crate) fn write(a: &AreaLater, w: &mut Writer) {
    w.u32(a.builders.len() as u32);
    for (&id, b) in &a.builders {
        w.u32(id).str(tier_key(b.tier)).u32(u32::from(b.link));
        w.u32(b.upgrades.len() as u32);
        for u in &b.upgrades {
            w.str(super::area_state::upgrade_key(*u));
        }
    }
    w.u32(a.undo.records().len() as u32);
    for rec in a.undo.records() {
        w.u32(rec.len() as u32);
        for c in rec {
            put_cell(w, c.cell);
            w.u32(c.before)
                .u32(c.after)
                .u32(c.version_before)
                .u32(c.version_after);
        }
    }
    match &a.clip {
        Some(k) => {
            w.u32(1).u32(k.dims[0]).u32(k.dims[1]).u32(k.dims[2]);
            for b in &k.blocks {
                w.u32(*b);
            }
        }
        None => {
            w.u32(0);
        }
    }
    match &a.config {
        Some(m) => {
            w.u32(1);
            for f in m.faces {
                w.u32(u32::from(f));
            }
            w.u32(u32::from(m.tier)).u32(m.filter.len() as u32);
            for f in &m.filter {
                w.str(f);
            }
        }
        None => {
            w.u32(0);
        }
    }
    w.u32(a.stakes.len() as u32);
    for s in &a.stakes {
        put_cell(w, *s);
    }
    match a.dotted {
        Some(t) => w.u32(1).u64(t),
        None => w.u32(0).u64(0),
    };
}

pub(crate) fn read(r: &mut Reader<'_>) -> Result<AreaLater, String> {
    let mut a = AreaLater::default();
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let key = r.str()?;
        let tier = Tier::ALL
            .into_iter()
            .find(|t| tier_key(*t) == key)
            .ok_or("型号非法")?;
        let mut b = Builder::new(tier);
        b.link = r.u32()? == 1;
        for _ in 0..r.u32()? {
            let k = r.str()?;
            let up = UPGRADES
                .iter()
                .find(|(_, n)| *n == k)
                .ok_or("升级件非法")?
                .0;
            b.install(up)
                .map_err(|e| format!("升级件记录无效：{e:?}"))?;
        }
        if a.builders.insert(id, b).is_some() {
            return Err("建造器编号重复".into());
        }
    }
    let recs = r.u32()? as usize;
    if recs > UNDO_DEPTH {
        return Err("撤销记录超过深度".into());
    }
    let mut records = Vec::new();
    for _ in 0..recs {
        let mut rec = Vec::new();
        for _ in 0..r.u32()? {
            rec.push(Change {
                cell: get_cell(r)?,
                before: r.u32()?,
                after: r.u32()?,
                version_before: r.u32()?,
                version_after: r.u32()?,
            });
        }
        if rec.is_empty() || rec.len() as u64 > MAX_CELLS {
            return Err("撤销记录非法".into());
        }
        records.push(rec);
    }
    a.undo = UndoLog::from_records(records);
    if r.u32()? == 1 {
        let dims = [r.u32()?, r.u32()?, r.u32()?];
        let total = dims.iter().map(|&d| u64::from(d)).product::<u64>();
        if total == 0 || total > MAX_CELLS {
            return Err("复制记录非法".into());
        }
        let blocks = (0..total).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        a.clip = Some(Clip { dims, blocks });
    }
    if r.u32()? == 1 {
        let byte = |r: &mut Reader<'_>| -> Result<u8, String> {
            u8::try_from(r.u32()?).map_err(|_| "机器配置非法".to_string())
        };
        let mut faces = [0u8; 6];
        for f in &mut faces {
            *f = byte(r)?;
        }
        let tier = byte(r)?;
        let filter = (0..r.u32()?)
            .map(|_| r.str().map(String::from))
            .collect::<Result<Vec<_>, _>>()?;
        a.config = Some(MachineSettings {
            faces,
            tier,
            filter,
        });
    }
    for _ in 0..r.u32()? {
        a.stakes.push(get_cell(r)?);
    }
    let (flag, t) = (r.u32()?, r.u64()?);
    a.dotted = (flag == 1).then_some(t);
    Ok(a)
}
