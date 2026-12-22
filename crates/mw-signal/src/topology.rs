//! 摆放与拆除：维护网的成员、谁驱动谁、谁读谁。
//!
//! 一批改动按“先拆、再切网、后摆、最后重连邻居”处理。并网时小网并入大网；切网见 `split`。

use crate::cells::{near_key, next, Slot, FACES};
use crate::{driver_ref, net_ref, Cell, CellMap, Circuit, Edit, Net, Op, Part, MAX_DELAY, NONE};
use std::collections::BTreeMap;

impl Circuit {
    pub(crate) fn placed(&self, cell: Cell) -> Option<Part> {
        Some(match self.cells.get(cell) {
            Slot::Empty => return None,
            Slot::Wire(n) => Part::Wire {
                color: self.nets[n as usize].color,
            },
            Slot::Driver(d) => self.drivers.part[d as usize],
            Slot::Sink(_) => Part::Sink,
        })
    }

    pub(crate) fn driver_at(&self, cell: Cell) -> Option<u32> {
        match self.cells.get(cell) {
            Slot::Driver(d) => Some(d),
            _ => None,
        }
    }

    /// 让攒下的摆放立即生效。[`Circuit::step`] 会自动调用，只有要在两步之间查强度时才需要。
    pub fn settle(&mut self) {
        if self.edits.is_empty() {
            return;
        }
        self.leave_sweep();
        if self.nets.is_empty() {
            self.new_net(0, 0);
        }
        let mut edits: Vec<_> = self.edits.drain().collect();
        edits.sort_unstable_by_key(|(c, _)| near_key(c));
        let mut seeds: BTreeMap<u32, Vec<Cell>> = BTreeMap::new();
        // 元件换元件时沿用的输出。
        let mut kept: CellMap<u8> = CellMap::default();
        for &(cell, Edit { part: new, anew }) in &edits {
            match self.cells.get(cell) {
                Slot::Empty => continue,
                Slot::Wire(net) => {
                    self.nets[net as usize].cells -= 1;
                    seeds.entry(net).or_default().push(cell);
                }
                Slot::Driver(d) => {
                    if !anew && matches!(new, Some(Part::Gate { .. })) {
                        kept.insert(cell, self.value[driver_ref(d) as usize]);
                    }
                    self.remove_driver(d);
                }
                Slot::Sink(s) => {
                    self.sinks.used[s as usize] = false;
                    let input = &mut self.sinks.input[s as usize];
                    for old in std::mem::replace(input, [NONE; 6]) {
                        self.resubscribe(old, NONE, (s << 1) | 1);
                    }
                    self.sinks.free.push(s);
                }
            }
            self.cells.set(cell, Slot::Empty);
        }
        let mut relink: Vec<Cell> = Vec::new();
        let cut_nets: Vec<u32> = seeds.keys().copied().collect();
        for (net, cut) in seeds {
            self.split(net, &cut, &mut relink);
        }
        for &(cell, Edit { part: new, .. }) in &edits {
            match new {
                None => {}
                Some(Part::Wire { color }) => self.add_wire(cell, color, &mut relink),
                Some(Part::Sink) => self.add_sink(cell),
                Some(part) => self.add_driver(cell, part, kept.get(&cell).copied()),
            }
        }
        for &(cell, _) in &edits {
            relink.push(cell);
            relink.extend((0..FACES.len()).map(|f| next(cell, f)));
        }
        relink.sort_unstable_by_key(near_key);
        relink.dedup();
        for cell in relink {
            self.relink(cell);
        }
        self.free_empty_nets(cut_nets);
        self.refresh_nets();
    }

    fn remove_driver(&mut self, d: u32) {
        let i = d as usize;
        self.refeed(d, [NONE; 6]);
        self.drivers.gen[i] = self.drivers.gen[i].wrapping_add(1);
        self.drivers.part[i] = Part::Source;
        self.drivers.op[i] = Op::Pass;
        self.drivers.delay[i] = 0;
        // 读者名单不清：同一格换元件时编号会原样重用，读者的指向没变就不会重新登记。
        for old in std::mem::replace(&mut self.drivers.input[i], [NONE; 3]) {
            self.resubscribe(old, NONE, d << 1);
        }
        self.drivers.free.push(d);
    }

    fn add_driver(&mut self, cell: Cell, part: Part, kept: Option<u8>) {
        let t = &mut self.drivers;
        let d = t.free.pop().unwrap_or_else(|| {
            t.cell.push(cell);
            t.gen.push(0);
            t.part.push(part);
            t.op.push(Op::Pass);
            t.delay.push(0);
            t.goal.push(0);
            t.pipe.push(0);
            t.input.push([NONE; 3]);
            t.feeds.push([NONE; 6]);
            t.readers.push(Default::default());
            t.marked.push(false);
            t.flips.push(0);
            t.busy.push(false);
            t.cell.len() as u32 - 1
        });
        let i = d as usize;
        let level = kept.unwrap_or(0);
        t.cell[i] = cell;
        t.busy[i] = false;
        t.part[i] = part;
        t.goal[i] = level;
        // 延时为 0 表示信号源，不参与求值。
        (t.op[i], t.delay[i]) = match part {
            Part::Gate { op, delay, .. } => (op, delay.clamp(1, MAX_DELAY)),
            _ => (Op::Pass, 0),
        };
        self.set_value(driver_ref(d), level);
        self.cells.set(cell, Slot::Driver(d));
    }

    fn add_sink(&mut self, cell: Cell) {
        self.sink_order.clear();
        let t = &mut self.sinks;
        let s = t.free.pop().unwrap_or_else(|| {
            t.cell.push(cell);
            t.level.push(0);
            t.input.push([NONE; 6]);
            t.used.push(true);
            t.marked.push(false);
            t.flips.push(0);
            t.busy.push(false);
            t.cell.len() as u32 - 1
        });
        let i = s as usize;
        t.cell[i] = cell;
        t.busy[i] = false;
        t.level[i] = 0;
        t.input[i] = [NONE; 6];
        t.used[i] = true;
        self.cells.set(cell, Slot::Sink(s));
    }

    pub(crate) fn new_net(&mut self, color: u8, level: u8) -> u32 {
        let net = Net {
            color,
            ..Net::default()
        };
        if let Some(n) = self.net_free.pop() {
            self.nets[n as usize] = net;
            self.set_value(net_ref(n), level);
            return n;
        }
        self.nets.push(net);
        self.net_marked.push(false);
        let n = self.nets.len() as u32 - 1;
        self.set_value(net_ref(n), level);
        n
    }

    fn set_value(&mut self, r: u32, level: u8) {
        if self.value.len() <= r as usize {
            self.value.resize(r as usize + 1, 0);
        }
        self.value[r as usize] = level;
    }

    fn add_wire(&mut self, cell: Cell, color: u8, relink: &mut Vec<Cell>) {
        let mut around: Vec<(u32, Cell)> = Vec::new();
        for f in 0..FACES.len() {
            let at = next(cell, f);
            if let Slot::Wire(n) = self.cells.get(at) {
                if self.nets[n as usize].color == color && around.iter().all(|a| a.0 != n) {
                    around.push((n, at));
                }
            }
        }
        around.sort_unstable_by_key(|&(n, _)| std::cmp::Reverse(self.nets[n as usize].cells));
        let home = match around.first() {
            Some(&(n, _)) => n,
            None => self.new_net(color, 0),
        };
        for &(small, at) in around.iter().skip(1) {
            let moved = self.recolor(at, small, home, relink);
            self.nets[home as usize].cells += moved;
            self.nets[small as usize].cells = 0;
            self.retire(small);
        }
        self.nets[home as usize].cells += 1;
        self.cells.set(cell, Slot::Wire(home));
    }

    /// 从 `start` 沿 `from` 网把相连的格子改归 `to`，返回格数。贴着它们的件进待重连名单。
    fn recolor(&mut self, start: Cell, from: u32, to: u32, relink: &mut Vec<Cell>) -> u32 {
        let mut stack = vec![start];
        self.cells.set(start, Slot::Wire(to));
        let mut moved = 0;
        while let Some(c) = stack.pop() {
            moved += 1;
            for f in 0..FACES.len() {
                let at = next(c, f);
                match self.cells.get(at) {
                    Slot::Wire(n) if n == from => {
                        self.cells.set(at, Slot::Wire(to));
                        stack.push(at);
                    }
                    Slot::Driver(_) | Slot::Sink(_) => {
                        relink.push(at);
                    }
                    _ => {}
                }
            }
        }
        moved
    }

    /// 重新找一格上的件的输入与输出去向；有变动就安排重算。
    fn relink(&mut self, cell: Cell) {
        match self.cells.get(cell) {
            Slot::Empty | Slot::Wire(_) => {}
            Slot::Driver(d) => {
                let part = self.drivers.part[d as usize];
                let mut feeds = [NONE; 6];
                if let Part::Gate { dir, .. } = part {
                    if let Slot::Wire(n) = self.cells.get(dir.from(cell)) {
                        feeds[0] = n;
                    }
                    let input = [2, 3, 1].map(|q| self.source_at(dir.turned(q).from(cell), cell));
                    let old = std::mem::replace(&mut self.drivers.input[d as usize], input);
                    for (o, n) in old.into_iter().zip(input) {
                        self.resubscribe(o, n, d << 1);
                    }
                    self.mark_driver(d);
                } else {
                    for (f, feed) in feeds.iter_mut().enumerate() {
                        if let Slot::Wire(n) = self.cells.get(next(cell, f)) {
                            *feed = n;
                        }
                    }
                }
                self.refeed(d, feeds);
            }
            Slot::Sink(s) => {
                let input = std::array::from_fn(|f| self.source_at(next(cell, f), cell));
                let old = std::mem::replace(&mut self.sinks.input[s as usize], input);
                for (o, n) in old.into_iter().zip(input) {
                    self.resubscribe(o, n, (s << 1) | 1);
                }
                self.mark_sink(s);
            }
        }
    }

    /// 从 `to` 这一格看过去，`at` 能不能给信号。元件只从正面给。
    fn source_at(&self, at: Cell, to: Cell) -> u32 {
        match self.cells.get(at) {
            Slot::Wire(n) => net_ref(n),
            Slot::Driver(d) => match self.drivers.part[d as usize] {
                Part::Gate { dir, .. } if dir.from(at) != to => NONE,
                _ => driver_ref(d),
            },
            _ => NONE,
        }
    }

    pub(crate) fn refeed(&mut self, d: u32, feeds: [u32; 6]) {
        let level = self.value[driver_ref(d) as usize] as usize;
        let old = std::mem::replace(&mut self.drivers.feeds[d as usize], feeds);
        for n in old.into_iter().filter(|&n| n != NONE) {
            self.nets[n as usize].count[level] -= 1;
            self.touch(n);
        }
        for n in feeds.into_iter().filter(|&n| n != NONE) {
            self.nets[n as usize].count[level] += 1;
            self.touch(n);
        }
    }
}
