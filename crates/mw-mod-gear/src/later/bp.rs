//! 蓝图与投影后期：蓝图册、扫描与文本蓝图、变换投影、层切换、显示设置、材料清单。

use super::bp_state::{BpLater, LEDGER_CAP, MODES};
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_blueprint_projection_later::{
    material_rows, purchase_list, shortfall, status_of, Blueprint, BlueprintError, BookError,
    CellStatus, Placed, SaveMode, Selection, Transform, ViewState,
};
use std::collections::BTreeMap;

pub(crate) use super::bp_state::view as bp_view;
pub use super::bp_state::{BlueprintLaterView, ProjectionView};

const OPS: [&str; 14] = [
    "bp_cell",
    "bp_scan",
    "bp_import",
    "bp_export",
    "bp_switch",
    "bp_load",
    "bp_unload",
    "bp_reload",
    "bp_mode",
    "bp_layer",
    "bp_display",
    "bp_status",
    "bp_materials",
    "bp_share",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

fn book_err(e: BookError) -> String {
    match e {
        BookError::Full => "蓝图册已满 16 张".into(),
        BookError::NameTaken => "另存的名称已被占用".into(),
        BookError::NotFound => "蓝图册里没有该名称".into(),
    }
}

fn save_mode(parts: &mut Parts<'_>) -> Result<SaveMode, String> {
    match parts.next().ok_or("缺少保存方式")? {
        "overwrite" => Ok(SaveMode::Overwrite),
        "save_as" => Ok(SaveMode::SaveAs),
        other => Err(format!("未知保存方式：{other}")),
    }
}

fn name_of(parts: &mut Parts<'_>) -> Result<String, String> {
    Ok(parts.next().ok_or("缺少蓝图名称")?.to_string())
}

/// 当前投影展开成世界里的格；没有加载则报错。
fn projected(b: &BpLater) -> Result<Vec<Placed>, String> {
    let rec = b.slot.loaded().ok_or("没有加载投影")?;
    let bp = b.book.share(&rec.name).map_err(book_err)?;
    Ok(rec.transform.project(&bp))
}

fn counts(text: &str) -> Result<BTreeMap<String, u32>, String> {
    let mut out = BTreeMap::new();
    if text == "-" {
        return Ok(out);
    }
    for item in text.split(',') {
        let (k, n) = item.split_once('=').ok_or("库存须写成 方块=数量,…")?;
        out.insert(k.to_string(), n.parse().map_err(|_| "库存数量非法")?);
    }
    Ok(out)
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    _now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    let b = &mut sys.later.bp;
    let out = match op {
        "bp_cell" => {
            let p = [
                next_num(parts, "x")?,
                next_num(parts, "y")?,
                next_num(parts, "z")?,
            ];
            let id = parts.next().ok_or("缺少方块（清空写 -）")?.to_string();
            let facing: u8 = next_num(parts, "facing")?;
            ensure_end(parts)?;
            if facing > 3 {
                return Err("朝向只能是 0 到 3".into());
            }
            if id == "-" {
                b.blocks.remove(&p);
            } else if b.blocks.insert(p, (id, facing)).is_none() && b.blocks.len() > LEDGER_CAP {
                b.blocks.remove(&p);
                return Err("方块账本已满，世界宿主未接入".into());
            }
            Vec::new()
        }
        "bp_scan" => {
            let (name, author) = (name_of(parts)?, parts.next().ok_or("缺少作者")?.to_string());
            let mode = save_mode(parts)?;
            let mut c = [0i32; 6];
            for v in &mut c {
                *v = next_num(parts, "坐标")?;
            }
            ensure_end(parts)?;
            let sel = Selection::from_markers([c[0], c[1], c[2]], [c[3], c[4], c[5]]);
            if sel.size().iter().map(|&v| u64::from(v)).product::<u64>() > LEDGER_CAP as u64 {
                return Err("选区超过账本容量".into());
            }
            let bp = sel.scan(&name, &author, |p| b.blocks.get(&p).cloned());
            b.book.save(bp, mode).map_err(book_err)?;
            Vec::new()
        }
        "bp_import" => {
            let mode = save_mode(parts)?;
            let text = parts.collect::<Vec<_>>().join(" ");
            let bp = Blueprint::from_text(&text).map_err(|e| match e {
                BlueprintError::Parse(m) => format!("蓝图文本非法：{m}"),
                BlueprintError::NewerVersion(v) => format!("蓝图格式版本 {v} 高于本版本支持"),
                BlueprintError::Shape => "蓝图格数与尺寸、朝向表或方块表不一致".to_string(),
            })?;
            b.book.save(bp, mode).map_err(book_err)?;
            Vec::new()
        }
        "bp_export" | "bp_share" => {
            let name = name_of(parts)?;
            ensure_end(parts)?;
            b.book
                .share(&name)
                .map_err(book_err)?
                .to_text()
                .into_bytes()
        }
        "bp_switch" => {
            let name = name_of(parts)?;
            ensure_end(parts)?;
            b.book.switch(&name).map_err(book_err)?;
            Vec::new()
        }
        "bp_load" => {
            let name = name_of(parts)?;
            let turns: u8 = next_num(parts, "quarter_turns")?;
            let mirror: u8 = next_num(parts, "mirror")?;
            let offset = [
                next_num(parts, "x")?,
                next_num(parts, "y")?,
                next_num(parts, "z")?,
            ];
            ensure_end(parts)?;
            let bp = b.book.share(&name).map_err(book_err)?;
            if turns > 3 || mirror > 1 {
                return Err("旋转次数 0 到 3，翻转 0 或 1".into());
            }
            let t = Transform {
                quarter_turns: turns,
                mirror: mirror == 1,
                offset,
            };
            b.slot.load(&name, t);
            b.view = ViewState::new(bp.size[1]);
            Vec::new()
        }
        "bp_unload" => {
            ensure_end(parts)?;
            b.slot.loaded().ok_or("没有加载投影")?;
            b.slot.unload();
            Vec::new()
        }
        "bp_reload" => {
            ensure_end(parts)?;
            let name = b.slot.reload().ok_or("没有可恢复的投影记录")?.name.clone();
            b.view = ViewState::new(b.book.share(&name).map_err(book_err)?.size[1]);
            Vec::new()
        }
        "bp_mode" => {
            ensure_end(parts)?;
            b.view.mode = b.view.mode.next();
            MODES
                .iter()
                .find(|(m, _)| *m == b.view.mode)
                .map_or("", |(_, k)| k)
                .as_bytes()
                .to_vec()
        }
        "bp_layer" => {
            let delta: i32 = next_num(parts, "delta")?;
            ensure_end(parts)?;
            b.view.move_layer(delta);
            b.view.layer.to_le_bytes().to_vec()
        }
        "bp_display" => {
            let key = parts.next().ok_or("缺少设置项")?;
            let v: u8 = next_num(parts, "value")?;
            ensure_end(parts)?;
            match key {
                "visible" => b.display.visible = v == 1,
                "highlight" => b.display.highlight_missing = v == 1,
                "opacity" => b.display.set_opacity(v),
                other => return Err(format!("未知显示设置：{other}")),
            }
            Vec::new()
        }
        "bp_status" => {
            ensure_end(parts)?;
            let cells = projected(b)?;
            let world = |p: [i32; 3]| b.blocks.get(&p).map(|v| v.0.clone());
            let (mut shown, mut missing, mut wrong) = (0, 0, 0);
            for c in &cells {
                let st = status_of(&c.block, world(c.pos).as_deref());
                shown += u32::from(b.view.shows(c.layer, st));
                missing += u32::from(st == CellStatus::Missing);
                wrong += u32::from(st == CellStatus::Wrong);
            }
            format!(
                "total={};shown={shown};missing={missing};wrong={wrong}",
                cells.len()
            )
            .into_bytes()
        }
        _ => {
            let (bag, house) = (
                counts(parts.next().ok_or("缺少背包库存")?)?,
                counts(parts.next().ok_or("缺少仓库库存")?)?,
            );
            ensure_end(parts)?;
            let cells = projected(b)?;
            let world = |p: [i32; 3]| b.blocks.get(&p).map(|v| v.0.clone());
            let rows = material_rows(&cells, world, &bag, &house);
            let mut lines: Vec<String> = rows
                .iter()
                .map(|r| {
                    format!(
                        "{} {} {} {} {}",
                        r.block, r.need, r.placed, r.in_backpack, r.in_warehouse
                    )
                })
                .collect();
            let gap = purchase_list(&rows);
            lines.push(format!(
                "buy:{}",
                gap.iter()
                    .map(|(k, n)| format!("{k}={n}"))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
            let short = shortfall(&cells, world);
            lines.push(format!(
                "short:{}",
                short
                    .iter()
                    .map(|(k, n)| format!("{k}={n}"))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
            lines.join("\n").into_bytes()
        }
    };
    sys.dirty = true;
    Ok(out)
}
