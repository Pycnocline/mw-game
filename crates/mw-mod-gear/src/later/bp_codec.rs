//! 蓝图与投影后期组的存档编码。蓝图用文本蓝图格式，读回时重新校验。

use super::bp_state::{mode_key, BpLater, LEDGER_CAP, MODES};
use mw_gear::tools_blueprint_projection_later::{
    Blueprint, LoadedRecord, ProjectionSlot, SaveMode, Transform, ViewState,
};
use mw_runtime::{Reader, Writer};

fn put_record(w: &mut Writer, rec: Option<&LoadedRecord>) {
    match rec {
        Some(r) => {
            w.u32(1)
                .str(&r.name)
                .u32(u32::from(r.transform.quarter_turns))
                .u32(u32::from(r.transform.mirror));
            for v in r.transform.offset {
                w.u32(v as u32);
            }
        }
        None => {
            w.u32(0);
        }
    }
}

fn get_record(r: &mut Reader<'_>) -> Result<Option<LoadedRecord>, String> {
    if r.u32()? == 0 {
        return Ok(None);
    }
    let name = r.str()?.to_string();
    let quarter_turns = u8::try_from(r.u32()?).map_err(|_| "投影旋转次数非法")?;
    let mirror = r.u32()? == 1;
    let offset = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
    Ok(Some(LoadedRecord {
        name,
        transform: Transform {
            quarter_turns,
            mirror,
            offset,
        },
    }))
}

pub(crate) fn write(b: &BpLater, w: &mut Writer) {
    let names = b.book.names();
    w.u32(names.len() as u32);
    for n in &names {
        if let Ok(bp) = b.book.share(n) {
            w.str(&bp.to_text());
        }
    }
    w.str(b.book.current().map_or("", |c| c.name.as_str()));
    put_record(w, b.slot.loaded());
    put_record(w, b.slot.remembered());
    w.str(mode_key(b.view.mode))
        .u32(b.view.layer)
        .u32(b.view.layers);
    w.u32(u32::from(b.display.visible))
        .u32(u32::from(b.display.opacity))
        .u32(u32::from(b.display.highlight_missing));
    w.u32(b.blocks.len() as u32);
    for (p, (id, f)) in &b.blocks {
        w.u32(p[0] as u32)
            .u32(p[1] as u32)
            .u32(p[2] as u32)
            .str(id)
            .u32(u32::from(*f));
    }
}

pub(crate) fn read(r: &mut Reader<'_>) -> Result<BpLater, String> {
    let mut b = BpLater::default();
    for _ in 0..r.u32()? {
        let bp = Blueprint::from_text(r.str()?).map_err(|e| format!("蓝图记录无效：{e:?}"))?;
        b.book
            .save(bp, SaveMode::SaveAs)
            .map_err(|e| format!("蓝图册记录无效：{e:?}"))?;
    }
    let current = r.str()?.to_string();
    if !current.is_empty() {
        b.book.switch(&current).map_err(|_| "当前蓝图不在册内")?;
    }
    let (loaded, remembered) = (get_record(r)?, get_record(r)?);
    for rec in loaded.iter().chain(remembered.iter()) {
        b.book
            .share(&rec.name)
            .map_err(|_| "投影记录指向不存在的蓝图")?;
        if rec.transform.quarter_turns > 3 {
            return Err("投影旋转次数非法".into());
        }
    }
    b.slot = ProjectionSlot::from_parts(loaded, remembered);
    let key = r.str()?.to_string();
    let mode = MODES.iter().find(|(_, k)| *k == key).ok_or("显示档非法")?.0;
    let (layer, layers) = (r.u32()?, r.u32()?);
    if layers == 0 || layer >= layers {
        return Err("层号非法".into());
    }
    b.view = ViewState {
        mode,
        layer,
        layers,
    };
    let flag = |v: u32| {
        if v <= 1 {
            Ok(v == 1)
        } else {
            Err("显示开关非法")
        }
    };
    b.display.visible = flag(r.u32()?)?;
    b.display
        .set_opacity(u8::try_from(r.u32()?).map_err(|_| "透明度非法")?);
    b.display.highlight_missing = flag(r.u32()?)?;
    let n = r.u32()? as usize;
    if n > LEDGER_CAP {
        return Err("方块账本超过上限".into());
    }
    for _ in 0..n {
        let p = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
        let id = r.str()?.to_string();
        let f = u8::try_from(r.u32()?).map_err(|_| "朝向非法")?;
        if f > 3 {
            return Err("朝向非法".into());
        }
        b.blocks.insert(p, (id, f));
    }
    Ok(b)
}
