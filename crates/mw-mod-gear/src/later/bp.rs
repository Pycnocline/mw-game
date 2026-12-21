//! 蓝图与投影后期：蓝图册、扫描与文本蓝图、变换投影、层切换、显示设置、材料清单。

use super::bp_state::{BpLater, MODES};
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_blueprint_projection_later::{
    Blueprint, BlueprintError, BookError, Placed, SaveMode, Transform, ViewState,
};

pub(crate) use super::bp_state::view as bp_view;
pub use super::bp_state::{BlueprintLaterView, ProjectionView};

const OPS: [&str; 10] = [
    "bp_import",
    "bp_export",
    "bp_switch",
    "bp_load",
    "bp_unload",
    "bp_reload",
    "bp_mode",
    "bp_layer",
    "bp_display",
    "bp_share",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

pub(super) fn book_err(e: BookError) -> String {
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
pub(super) fn projected(b: &BpLater) -> Result<Vec<Placed>, String> {
    let rec = b.slot.loaded().ok_or("没有加载投影")?;
    let bp = b.book.share(&rec.name).map_err(book_err)?;
    Ok(rec.transform.project(&bp))
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    _now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    let b = &mut sys.later.bp;
    let out = match op {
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
        other => return Err(format!("未知蓝图命令：{other}")),
    };
    sys.dirty = true;
    Ok(out)
}
