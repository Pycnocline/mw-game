//! [`Site`] 的存档字节。方块外观不存，载入区块时从世界读。

use crate::site::{Site, BUTTON_STEPS, STEP_MS};
use crate::site_chip::Chips;
use crate::site_port::Links;
use mw_save::{Reader, Writer};
use mw_signal::{Cell, Circuit};
use mw_world::BlockPos;

/// 存档域名，每个维度一份。没有电路的维度不写。
pub const DOMAIN: &str = "signal-circuit";
const VERSION: u8 = 3;

fn put_cells<'a>(w: &mut Writer, cells: impl ExactSizeIterator<Item = &'a Cell>) {
    w.u32(cells.len() as u32);
    for c in cells {
        w.pos(BlockPos::new(c[0], c[1], c[2]));
    }
}

fn cells<C: FromIterator<Cell>>(r: &mut Reader<'_>) -> Result<C, String> {
    let n = r.u32()?;
    (0..n)
        .map(|_| r.pos().map(|p| [p.x, p.y, p.z]))
        .collect::<Result<C, String>>()
}

impl Site {
    /// 编码当前状态，没有任何电路时返回 `None`。对之后的推进没有影响。
    pub fn save(&mut self) -> Option<Vec<u8>> {
        if self.circuit.is_empty() {
            return None;
        }
        let mut w = Writer::new();
        w.u8(VERSION).u64(self.done.unwrap_or(0));
        put_cells(&mut w, self.buttons.keys());
        for until in self.buttons.values() {
            w.u64(*until);
        }
        put_cells(&mut w, self.stood.iter());
        // 没写成的门存成还没动过，读回后会再动一次。
        let doors: Vec<Cell> = self
            .doors
            .symmetric_difference(&self.retry)
            .copied()
            .collect();
        put_cells(&mut w, doors.iter());
        w.bytes(&self.circuit.save());
        self.links.save(&mut w);
        self.chips.save(&mut w);
        Some(w.finish())
    }

    /// 读回状态。方块外观等 [`Site::load_chunk`] 报告后才知道。
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let version = r.u8()?;
        match version {
            1..=VERSION => {}
            v => return Err(format!("不支持的信号电路版本 {v}")),
        }
        let mut site = Self::new();
        let done = r.u64()?;
        if done > u64::MAX / STEP_MS {
            return Err("信号电路的时刻超出范围".into());
        }
        site.done = Some(done);
        for cell in cells::<Vec<Cell>>(&mut r)? {
            site.buttons.insert(cell, 0);
        }
        for until in site.buttons.values_mut() {
            *until = r.u64()?;
            if *until > done + 1 + BUTTON_STEPS {
                return Err("按钮的弹起时刻超出范围".into());
            }
        }
        site.stood = cells(&mut r)?;
        site.doors = cells(&mut r)?;
        site.circuit = Circuit::load(r.bytes()?)?;
        // 第 1 版没有端口。
        if version > 1 {
            site.links = Links::load(&mut r)?;
        }
        // 第 2 版没有芯片。
        if version > 2 {
            site.chips = Chips::load(&mut r)?;
        }
        if !r.is_empty() {
            return Err("信号电路存档有多余字节".into());
        }
        Ok(site)
    }
}
