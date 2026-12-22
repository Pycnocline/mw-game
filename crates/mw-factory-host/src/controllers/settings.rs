//! 控制器的设置与存档：解析设置文本、装程序起名、回显、读写字节。

use super::{Controllers, Unit};
use crate::industry::Industry;
use mw_controller::Controller;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const PROGRAM: &str = "ctl:program:";
const NAME: &str = "ctl:name:";
const AT: &str = "ctl:at:";

/// 一条控制器设置。
pub(crate) enum Control {
    Program(mw_program::Program),
    Name(BlockPos, Option<String>),
}

impl Control {
    /// 不是控制器设置返回 `None`。
    pub(crate) fn parse(spec: &str) -> Option<Result<Self, String>> {
        if let Some(text) = spec.strip_prefix(PROGRAM) {
            let parsed = mw_program::from_luau(text).map_err(|e| e.to_string());
            return Some(parsed.map(|p| Self::Program(p.program)));
        }
        let rest = spec.strip_prefix(NAME)?;
        Some(name(rest).ok_or_else(|| format!("起名格式不对 {spec}")))
    }
}

fn name(text: &str) -> Option<Control> {
    let (at, label) = text.split_once(':')?;
    let mut v = at.split(',').map(|n| n.parse::<i32>().ok());
    let pos = BlockPos::new(v.next()??, v.next()??, v.next()??);
    if v.next().is_some() || label.chars().count() > mw_program::MAX_LABEL {
        return None;
    }
    let label = (!label.is_empty()).then(|| label.to_owned());
    Some(Control::Name(pos, label))
}

impl Controllers {
    /// 每个控制器的坐标和存档字节。
    pub(crate) fn save(&self) -> Vec<u8> {
        let mut out = (self.units.len() as u32).to_le_bytes().to_vec();
        for (p, unit) in &self.units {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            let bytes = unit.controller.save();
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        }
        out
    }
}

impl Industry {
    pub(crate) fn load_controllers(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut rest = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let (head, tail) = rest.split_at_checked(n).ok_or("控制器存档被截断")?;
            rest = tail;
            Ok(head)
        };
        let word = |b: &[u8]| -> [u8; 4] { b.try_into().unwrap_or_default() };
        for _ in 0..u32::from_le_bytes(word(take(4)?)) {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(word(take(4)?));
            }
            let len = u32::from_le_bytes(word(take(4)?)) as usize;
            let unit = Controller::load(take(len)?, |r| {
                self.select_items(&r.encode()).unwrap_or_default()
            })?;
            let pos = BlockPos::new(c[0], c[1], c[2]);
            self.controllers.units.insert(pos, Unit::new(unit));
        }
        Ok(())
    }

    pub(crate) fn configure_control(
        &mut self,
        cell: BlockPos,
        control: Control,
    ) -> Result<(), String> {
        let Some(mut unit) = self.controllers.units.remove(&cell) else {
            return Err(format!("{cell:?} 不是工厂控制器"));
        };
        let result = match control {
            Control::Program(program) => unit
                .controller
                .set_program(program, |r| {
                    self.select_items(&r.encode()).unwrap_or_default()
                })
                .map_err(|e| e.to_string()),
            Control::Name(pos, label) => unit
                .controller
                .set_label(pos, label)
                .then_some(())
                .ok_or_else(|| "起名的方块太多".to_owned()),
        };
        self.controllers.units.insert(cell, unit);
        result
    }

    /// 窗口回显：程序一行，连得到和起过名的格子各一行。
    pub(crate) fn control_config_of(&self, cell: BlockPos) -> Vec<String> {
        let Some(unit) = self.controllers.units.get(&cell) else {
            return Vec::new();
        };
        let program = mw_program::to_luau(unit.controller.program());
        let mut out = vec![format!("{PROGRAM}{program}")];
        let mut rows: BTreeMap<BlockPos, &str> = unit.reach.keys().map(|&p| (p, "")).collect();
        rows.extend(unit.controller.labels());
        for (p, label) in rows {
            out.push(format!("{AT}{},{},{}:{label}", p.x, p.y, p.z));
        }
        out
    }
}
