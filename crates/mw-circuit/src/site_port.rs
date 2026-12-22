//! 端口：机器、箱子这类不属于电路的方块，把自己的某几面接进电路。
//!
//! 电路与端口另一头（工厂）各按自己的节奏推进，互相只递带时刻的消息：每 [`LINK_MS`] 取样一次，
//! 取到的值再过 [`LINK_MS`] 才生效。所以两边只要相差不超过一个 [`LINK_MS`]，谁先推进、每次推进多久
//! 都不影响结果。代价是信号进出机器各慢一拍。

use crate::site::{Site, STEP_MS};
use mw_save::{Reader, Writer};
use mw_signal::{Cell, Part};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 端口取样的间隔，也是取样到生效的时间。与工厂面件的拍子一致。
pub const LINK_MS: u64 = 250;
const LINK_STEPS: u64 = LINK_MS / STEP_MS;

/// 端口一个输入面取到的值。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortInput {
    /// 从这个游戏时刻（毫秒）起生效。
    pub at_ms: u64,
    /// 端口所在格。
    pub cell: Cell,
    /// 面序号：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
    pub face: u8,
    /// 强度，`None` 是那一面外没有接信号线或别的信号件。
    pub level: Option<u8>,
}

/// 与端口另一头来往的消息。
#[derive(Clone, Debug, Default)]
pub(crate) struct Links {
    /// 到第几步起生效的输出。同一步同一面以后来的为准。
    incoming: BTreeMap<u64, BTreeMap<(Cell, u8), u8>>,
    /// 上次取样以来变过的输入面。
    moved: BTreeSet<(Cell, u8)>,
}

impl Links {
    pub(crate) fn is_quiet(&self) -> bool {
        self.incoming.is_empty() && self.moved.is_empty()
    }

    /// 那一格不再是端口：没生效的输出和没取样的输入面都作废。
    pub(crate) fn forget(&mut self, cell: Cell) {
        for due in self.incoming.values_mut() {
            for face in 0..6 {
                due.remove(&(cell, face));
            }
        }
        self.incoming.retain(|_, due| !due.is_empty());
        for face in 0..6 {
            self.moved.remove(&(cell, face));
        }
    }

    /// 写出还没生效的输出。取样进度不存：读档后输入面全部重报。
    pub(crate) fn save(&self, w: &mut Writer) {
        w.u32(self.incoming.values().map(BTreeMap::len).sum::<usize>() as u32);
        for (step, due) in &self.incoming {
            for (([x, y, z], face), level) in due {
                w.u64(*step).pos(BlockPos::new(*x, *y, *z));
                w.u8(*face).u8(*level);
            }
        }
    }

    pub(crate) fn load(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut links = Self::default();
        for _ in 0..r.u32()? {
            let step = r.u64()?;
            let BlockPos { x, y, z } = r.pos()?;
            let (face, level) = (r.u8()?, r.u8()?);
            let due = links.incoming.entry(step).or_default();
            due.insert(([x, y, z], face), level);
        }
        Ok(links)
    }
}

impl Site {
    pub(crate) fn is_port(&self, cell: Cell) -> bool {
        matches!(self.circuit.part(cell), Some(Part::Port { .. })) && !self.chips.has(cell)
    }

    /// 登记 `cell` 往外送信号的面 `outs` 与读信号的面 `ins`（第 n 位对应第 n 面），都为 0 是撤掉。
    /// 那一格已经是电路方块时不动它。面有增减时各输出从 0 开始，随后要重新 [`Site::drive_port`]。
    ///
    /// 要在 [`Site::edit`] 报完方块变化之后调用。返回面是否有增减。
    pub fn set_port(&mut self, cell: Cell, outs: u8, ins: u8) -> bool {
        let old = self.circuit.part(cell);
        if !matches!(old, None | Some(Part::Port { .. })) || self.chips.has(cell) {
            return false;
        }
        let part = (outs | ins != 0).then_some(Part::Port { outs, ins });
        if part.is_none() {
            self.links.forget(cell);
        }
        self.circuit.place(cell, part);
        // 对方重新登记时手里没有旧读数，没变的输入面也要重报。
        let faces = (0..6).filter(|f| ins & (1 << f) != 0);
        self.links.moved.extend(faces.map(|f| (cell, f)));
        old != part
    }

    /// 端口的一个输出面从 `at_ms` 起改为 `level`；已经过了就下一步生效。
    pub fn drive_port(&mut self, cell: Cell, face: u8, level: u8, at_ms: u64) {
        let step = at_ms.div_ceil(STEP_MS);
        let due = self.links.incoming.entry(step).or_default();
        due.insert((cell, face), level);
    }

    /// 只往外送信号的方块（例如库存信号口）：六面都送 `level`，从 `now_ms` 起生效；`None` 撤掉端口。
    ///
    /// 宿主每次推进前重报即可，强度没变时电路没有动静。
    pub fn emit(&mut self, cell: Cell, level: Option<u8>, now_ms: u64) {
        let Some(level) = level else {
            self.set_port(cell, 0, 0);
            return;
        };
        self.set_port(cell, 0x3f, 0);
        if self.is_port(cell) {
            for face in 0..6 {
                self.drive_port(cell, face, level, now_ms);
            }
        }
    }

    /// 有没有受控方块。有的话，一次推进越久，[`Site::held_every`] 要记的越多。
    pub fn has_receivers(&self) -> bool {
        !self.receivers.is_empty()
    }

    /// 有没有端口。有的话，两边每次推进都不要超过 [`LINK_MS`]。
    pub fn has_ports(&self) -> bool {
        self.circuit.ports() > self.chips.len()
    }

    /// 全部端口的格子，升序。登记的一方换了一份（例如读档）后，用它撤掉多余的。
    pub fn port_cells(&mut self) -> Vec<Cell> {
        self.circuit.settle();
        let parts = self.circuit.parts().into_iter();
        let chips = &self.chips;
        let ports = parts.filter(|(c, p)| matches!(p, Part::Port { .. }) && !chips.has(*c));
        ports.map(|(c, _)| c).collect()
    }

    /// 让全部输入面在下一次取样时重报一遍，读档后用。
    pub fn resend_ports(&mut self) {
        self.circuit.settle();
        for (cell, part) in self.circuit.parts() {
            if let (Part::Port { ins, .. }, false) = (part, self.chips.has(cell)) {
                let faces = (0..6).filter(|f| ins & (1 << f) != 0);
                self.links.moved.extend(faces.map(|f| (cell, f)));
            }
        }
    }

    /// 送达到第 `step` 步该生效的输出。
    pub(crate) fn deliver(&mut self, step: u64) {
        while let Some(due) = self.links.incoming.first_entry() {
            if *due.key() > step {
                return;
            }
            for ((cell, face), level) in due.remove() {
                self.circuit.set_port(cell, face, level);
            }
        }
    }

    /// 记下变过的输入面，到拍点时取样。
    pub(crate) fn sample_ports(&mut self, step: u64, out: &mut Vec<PortInput>) {
        let chips = &self.chips;
        let changed = self.circuit.port_changes().iter();
        let changed = changed.filter(|c| !chips.has(c.cell));
        let changed = changed.map(|c| (c.cell, c.face));
        self.links.moved.extend(changed);
        if step % LINK_STEPS != 0 {
            return;
        }
        for (cell, face) in std::mem::take(&mut self.links.moved) {
            out.push(PortInput {
                at_ms: step * STEP_MS + LINK_MS,
                cell,
                face,
                level: self.circuit.port_input(cell, face),
            });
        }
    }
}
