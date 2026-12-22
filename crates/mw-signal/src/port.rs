//! 端口件：一格的六个面各自进出，互不影响。每个输出面是一个只对着那一面的信号源，
//! 每个输入面是一个只看那一面的受控端，所以推进和存档都走现成的路。

use crate::cells::{next, Slot, FACES};
use crate::{driver_ref, Cell, Circuit, Part, MAX_LEVEL, NONE};

/// 受控端读全部六个面。
pub(crate) const WHOLE: u8 = u8::MAX;
/// 输入面外什么也没接。
pub(crate) const OPEN: u8 = u8::MAX;
/// 这一面没有对应的输出或输入。
const ABSENT: u32 = u32::MAX;

/// 端口，按列存放。
#[derive(Clone, Debug, Default)]
pub(crate) struct Ports {
    pub part: Vec<Part>,
    pub cell: Vec<Cell>,
    /// 各面输出用的驱动件编号。
    pub outs: Vec<[u32; 6]>,
    /// 各面输入用的受控端编号。
    pub ins: Vec<[u32; 6]>,
    pub free: Vec<u32>,
}

/// 端口一个输入面的变化。`None` 是那一面外没有接信号线或别的信号件，与接了但没有信号不同。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortChange {
    /// 端口所在格。
    pub cell: Cell,
    /// 面序号，见 [`FACES`]。
    pub face: u8,
    /// 上一步的强度。
    pub old: Option<u8>,
    /// 这一步的强度。
    pub new: Option<u8>,
}

fn known(level: u8) -> Option<u8> {
    (level != OPEN).then_some(level)
}

impl Circuit {
    /// 设置端口一个面的输出强度，超过上限按上限算，下一步起生效。那一面不是输出时返回假。
    pub fn set_port(&mut self, cell: Cell, face: u8, level: u8) -> bool {
        if self.edits.contains_key(&cell) {
            self.settle();
        }
        let Slot::Port(p) = self.cells.get(cell) else {
            return false;
        };
        match self.ports.outs[p as usize].get(usize::from(face)) {
            Some(&d) if d != ABSENT => self.drive(d, level.min(MAX_LEVEL)),
            _ => return false,
        }
        true
    }

    /// 端口一个输入面最近一步的强度，`None` 是没有接线，或那一面不是输入。
    pub fn port_input(&self, cell: Cell, face: u8) -> Option<u8> {
        let Slot::Port(p) = self.cells.get(cell) else {
            return None;
        };
        let &s = self.ports.ins[p as usize].get(usize::from(face))?;
        (s != ABSENT).then(|| known(self.sinks.level[s as usize]))?
    }

    /// 有没有端口。还没算进去的改动不计。
    pub fn has_ports(&self) -> bool {
        self.ports.part.len() > self.ports.free.len()
    }

    /// 最近一步里端口输入面的变化，按格、再按面升序。
    pub fn port_changes(&self) -> &[PortChange] {
        &self.port_changes
    }

    /// 各输出面与输入面现在的强度，存档用。不存在的面记 0。
    pub(crate) fn port_levels(&self, p: u32) -> [[u8; 6]; 2] {
        let i = p as usize;
        let at = |id: u32, v: &dyn Fn(u32) -> u8| if id == ABSENT { 0 } else { v(id) };
        [
            self.ports.outs[i].map(|d| at(d, &|d| self.value[driver_ref(d) as usize])),
            self.ports.ins[i].map(|s| at(s, &|s| self.sinks.level[s as usize])),
        ]
    }

    /// 读档：还原各面强度，不算变化。
    pub(crate) fn restore_port(&mut self, p: u32, levels: [[u8; 6]; 2]) {
        let [outs, ins] = levels;
        for (d, level) in self.ports.outs[p as usize].into_iter().zip(outs) {
            if d != ABSENT {
                self.drive(d, level);
            }
        }
        for (s, level) in self.ports.ins[p as usize].into_iter().zip(ins) {
            if s != ABSENT {
                self.sinks.level[s as usize] = level;
            }
        }
    }

    pub(crate) fn strongest_input(&self, p: u32) -> u8 {
        let ins = self.ports.ins[p as usize].iter().filter(|&&s| s != ABSENT);
        ins.filter_map(|&s| known(self.sinks.level[s as usize]))
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn add_port(&mut self, cell: Cell, outs: u8, ins: u8) {
        let has = |mask: u8, f: usize| mask & (1 << f) != 0;
        let part = Part::Port { outs, ins };
        let outs = std::array::from_fn(|f| match has(outs, f) {
            true => self.add_driver(cell, Part::Source, None),
            false => ABSENT,
        });
        let ins = std::array::from_fn(|f| match has(ins, f) {
            true => self.add_sink(cell, f as u8),
            false => ABSENT,
        });
        let t = &mut self.ports;
        let p = t.free.pop().unwrap_or_else(|| {
            t.part.push(part);
            t.cell.push(cell);
            t.outs.push(outs);
            t.ins.push(ins);
            t.part.len() as u32 - 1
        });
        let i = p as usize;
        (t.part[i], t.cell[i], t.outs[i], t.ins[i]) = (part, cell, outs, ins);
        self.cells.set(cell, Slot::Port(p));
    }

    pub(crate) fn remove_port(&mut self, p: u32) {
        for d in self.ports.outs[p as usize]
            .into_iter()
            .filter(|&d| d != ABSENT)
        {
            self.remove_driver(d);
        }
        for s in self.ports.ins[p as usize]
            .into_iter()
            .filter(|&s| s != ABSENT)
        {
            self.remove_sink(s);
        }
        self.ports.free.push(p);
    }

    pub(crate) fn relink_port(&mut self, p: u32) {
        let i = p as usize;
        let cell = self.ports.cell[i];
        for f in 0..FACES.len() {
            let (d, s) = (self.ports.outs[i][f], self.ports.ins[i][f]);
            let at = next(cell, f);
            if d != ABSENT {
                let mut feeds = [NONE; 6];
                if let Slot::Wire(n) = self.cells.get(at) {
                    feeds[0] = n;
                }
                self.refeed(d, feeds);
            }
            if s != ABSENT {
                let new = self.source_at(at, cell);
                let old = std::mem::replace(&mut self.sinks.input[s as usize][0], new);
                self.resubscribe(old, new, (s << 1) | 1);
                self.mark_sink(s);
            }
        }
    }

    /// 从 `to` 这一格看过去，端口对着它的那一面给什么。
    pub(crate) fn port_source(&self, p: u32, to: Cell) -> u32 {
        let i = p as usize;
        let face = (0..FACES.len()).find(|&f| next(self.ports.cell[i], f) == to);
        match face.map(|f| self.ports.outs[i][f]) {
            Some(d) if d != ABSENT => driver_ref(d),
            _ => NONE,
        }
    }

    /// 报告端口的一个输入面。
    pub(crate) fn report_port(&mut self, i: usize) {
        let input = self.sinks.input[i][0];
        let new = match input {
            NONE => OPEN,
            r => self.value[r as usize],
        };
        let old = std::mem::replace(&mut self.sinks.level[i], new);
        if old != new {
            self.port_changes.push(PortChange {
                cell: self.sinks.cell[i],
                face: self.sinks.face[i],
                old: known(old),
                new: known(new),
            });
        }
    }

    pub(crate) fn remove_sink(&mut self, s: u32) {
        self.sinks.used[s as usize] = false;
        let input = &mut self.sinks.input[s as usize];
        for old in std::mem::replace(input, [NONE; 6]) {
            self.resubscribe(old, NONE, (s << 1) | 1);
        }
        self.sinks.free.push(s);
    }

    pub(crate) fn add_sink(&mut self, cell: Cell, face: u8) -> u32 {
        self.sink_order.clear();
        let t = &mut self.sinks;
        let s = t.free.pop().unwrap_or_else(|| {
            t.cell.push(cell);
            t.level.push(0);
            t.input.push([NONE; 6]);
            t.used.push(true);
            t.face.push(face);
            t.marked.push(false);
            t.flips.push(0);
            t.busy.push(false);
            t.cell.len() as u32 - 1
        });
        let i = s as usize;
        t.cell[i] = cell;
        t.busy[i] = false;
        t.level[i] = if face == WHOLE { 0 } else { OPEN };
        t.input[i] = [NONE; 6];
        t.used[i] = true;
        t.face[i] = face;
        s
    }
}
