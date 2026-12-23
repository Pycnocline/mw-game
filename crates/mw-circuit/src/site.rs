//! 一个维度的全部信号电路。
//!
//! 宿主的固定用法：[`Site::load_chunk`] 对账新载入的区块，[`Site::edit`] 报告之后的每次方块变化，
//! [`Site::advance`] 按游戏时间推进，再把 [`Output::writes`] 写回世界；写成后照常由 `edit` 报回来。
//! 区块卸载时调用 [`Site::unload_chunk`]，其中的电路照常运算，外观等重新载入时对上。
//!
//! 推进只发生在 [`STEP_MS`] 的整数倍时刻，与宿主多久调用一次无关。

use crate::piece::{Piece, Switch};
use crate::sensor::{Senses, Sensor};
use crate::site_chip::Chips;
use crate::site_hold::Trace;
use crate::site_port::{Links, PortInput};
use mw_signal::{Cell, Change, Circuit};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// 一步的游戏毫秒数。
pub const STEP_MS: u64 = 50;
/// 按钮按下后保持的步数（暂定值）。
pub const BUTTON_STEPS: u64 = 20;
/// 每隔多少步更新一次外观，也就是同一格最多多久换一次方块。
pub const LOOK_STEPS: u64 = 5;
/// 一次外观更新最多换多少格，剩下的排到下一次（暂定值）。
pub const LOOK_BUDGET: usize = 1024;

/// 推进的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// 要换的方块。同一格只出现一次。
    pub writes: Vec<(Cell, Piece)>,
    /// 受控方块（[`crate::RECEIVERS`]）的输入变化，按发生先后，同一步内按坐标升序。
    /// `old` 为 0 而 `new` 大于 0 就是刚收到信号。
    pub signals: Vec<Change>,
    /// 端口输入面的取样，按时刻、再按格与面升序。交给登记端口的一方。
    pub ports: Vec<PortInput>,
}

/// 世界里现有的一格电路方块（信号线除外）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub piece: Piece,
    pub busy: bool,
    pub queued: bool,
    /// 所在区块是否载入。没载入时照常运算，但不换方块，也不通知受控方块。
    pub loaded: bool,
}

/// 一个维度的全部信号电路，见模块说明。
#[derive(Clone, Debug, Default)]
pub struct Site {
    pub(crate) circuit: Circuit,
    /// 已推进到第几个 [`STEP_MS`]，还没推进过是 `None`。
    pub(crate) done: Option<u64>,
    /// 按着的按钮与弹起的时刻。
    pub(crate) buttons: BTreeMap<Cell, u64>,
    /// 踩着的压力板。
    pub(crate) stood: BTreeSet<Cell>,
    /// 因信号而打开的门，按下半格记。
    pub(crate) doors: BTreeSet<Cell>,
    /// 上次没写成、要再动一次的门，按下半格记。
    pub(crate) retry: BTreeSet<Cell>,
    pub(crate) shown: HashMap<Cell, Shown>,
    pub(crate) queue: VecDeque<Cell>,
    /// 受控方块，不论所在区块是否载入。
    pub(crate) receivers: BTreeSet<Cell>,
    pub(crate) trace: Trace,
    pub(crate) links: Links,
    pub(crate) chips: Chips,
    /// 传感器看到的现状与各个时钟的位置。
    pub(crate) senses: Senses,
    pub(crate) clocks: BTreeSet<Cell>,
}

pub(crate) fn lower_half(cell: Cell, upper: bool) -> Cell {
    [cell[0], cell[1] - i32::from(upper), cell[2]]
}

impl Site {
    /// 空电路。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已推进到的时刻，按 [`STEP_MS`] 取整；还没推进过是 `None`。
    pub fn now_ms(&self) -> Option<u64> {
        self.done.map(|n| n * STEP_MS)
    }

    /// 没有任何电路方块。
    pub fn is_empty(&self) -> bool {
        self.circuit.is_empty() && self.shown.is_empty()
    }

    /// `cell` 当前的信号强度，不是电路方块时为 0。
    pub fn level(&self, cell: Cell) -> u8 {
        self.circuit.level(cell)
    }

    /// 核心的读数，给性能统计用。
    pub fn stats(&self) -> mw_signal::Stats {
        self.circuit.stats()
    }

    /// 报告一格变成了什么，不是电路方块就给 `None`。按钮变成按下状态就从此刻开始计时。
    pub fn edit(&mut self, cell: Cell, piece: Option<Piece>) {
        if let Some(Piece::Switch(Switch::Button, on)) = piece {
            if on {
                // 从下一步起接通整 `BUTTON_STEPS` 步。
                let until = self.done.unwrap_or(0) + 1 + BUTTON_STEPS;
                self.buttons.entry(cell).or_insert(until);
            } else {
                self.buttons.remove(&cell);
            }
        }
        self.put(cell, piece);
    }

    /// 对账一个刚载入的立方体区域：`present` 是其中现有的电路方块，记录里多出来的一律拆掉。
    pub fn load_chunk(&mut self, min: Cell, side: i32, present: &[(Cell, Piece)]) {
        let now: BTreeSet<Cell> = present.iter().map(|p| p.0).collect();
        for cell in self.cells_in(min, side) {
            // 端口不是方块，由登记它的一方拆。
            if !now.contains(&cell) && !self.is_port(cell) {
                self.put(cell, None);
            }
        }
        for &(cell, piece) in present {
            self.put(cell, Some(piece));
        }
    }

    /// 一个立方体区域卸载了。
    pub fn unload_chunk(&mut self, min: Cell, side: i32) {
        for cell in self.cells_in(min, side) {
            if let Some(s) = self.shown.get_mut(&cell) {
                s.loaded = false;
            }
        }
    }

    /// 宿主漏看了变化，准备重新报告全部已载入的区块：先当作都没载入。
    pub fn unload_all(&mut self) {
        for s in self.shown.values_mut() {
            s.loaded = false;
        }
    }

    /// 这几格的外观没能写进世界，下次更新时再核对。
    pub fn recheck(&mut self, cells: impl IntoIterator<Item = Cell>) {
        for cell in cells {
            if let Some(Piece::Door { upper, .. }) = self.shown.get(&cell).map(|s| s.piece) {
                // 门平时只在信号变化时动作，没写成的要另外记下。
                self.retry.insert(lower_half(cell, upper));
            }
            self.enqueue(cell);
        }
    }

    fn put(&mut self, cell: Cell, piece: Option<Piece>) {
        let kept = piece.filter(|p| !matches!(p, Piece::Wire(_)));
        let old = match kept {
            Some(piece) => {
                let old = self.shown.get(&cell).copied();
                // 设置和朝向没变就是同一件，外观记录接着用。
                let same = old.filter(|o| o.piece.part() == piece.part());
                let (busy, queued) = (same.is_some_and(|o| o.busy), old.is_some_and(|o| o.queued));
                let new = Shown {
                    piece,
                    busy,
                    queued,
                    loaded: true,
                };
                self.shown.insert(cell, new)
            }
            None => self.shown.remove(&cell),
        };
        let old = old.map(|o| o.piece);
        if matches!(piece, Some(Piece::Receiver(_))) {
            self.receivers.insert(cell);
        } else {
            self.receivers.remove(&cell);
        }
        if matches!(old, Some(Piece::Switch(..))) && !matches!(piece, Some(Piece::Switch(..))) {
            self.buttons.remove(&cell);
            self.stood.remove(&cell);
        }
        if let (Some(Piece::Door { upper, .. }), None) = (old, kept) {
            self.doors.remove(&lower_half(cell, upper));
            self.retry.remove(&lower_half(cell, upper));
        }
        if piece.is_some() {
            // 那一格先前若是机器的端口，发给它的消息不能落到新来的件上。
            self.links.forget(cell);
        }
        let part = self.chips.seat(cell, piece);
        self.circuit.place(cell, part);
        if matches!(piece, Some(Piece::Sensor(Sensor::Clock(_)))) {
            self.clocks.insert(cell);
        } else {
            self.clocks.remove(&cell);
        }
        if let Some(Piece::Switch(..) | Piece::Sensor(_)) = piece {
            let fresh = !matches!(old, Some(Piece::Switch(..) | Piece::Sensor(_)));
            self.refresh_source(cell, fresh);
        }
        // 放下时的外观可能与强度对不上（改了设置、一步内拆了又放、上次存档留下的），核对一次。
        self.enqueue(cell);
    }

    pub(crate) fn enqueue(&mut self, cell: Cell) {
        if let Some(s) = self.shown.get_mut(&cell) {
            if !std::mem::replace(&mut s.queued, true) {
                self.queue.push_back(cell);
            }
        }
    }

    /// 推进到游戏时间 `now_ms`。`feet` 是各个身体脚下所在的格子。
    /// 第一次调用只对准时间，不补算之前的步。时间倒退时也重新对准。
    pub fn advance(&mut self, now_ms: u64, feet: &[Cell]) -> Output {
        self.run(now_ms, feet, true)
    }

    /// 同 [`Site::advance`]，用于没有人看着的维度：电路照常运算，外观和门攒到下次 `advance` 再换。
    pub fn advance_unseen(&mut self, now_ms: u64) -> Output {
        self.run(now_ms, &[], false)
    }

    fn run(&mut self, now_ms: u64, feet: &[Cell], seen: bool) -> Output {
        let target = now_ms / STEP_MS;
        let mut signals = Vec::new();
        let mut ports = Vec::new();
        // 一次推进很多步时，同一格只留最后的样子。
        let mut writes = BTreeMap::new();
        self.stand(feet);
        let mut done = self.align(target);
        self.trace.from = done;
        self.trace.changes.clear();
        while done < target {
            if self.is_quiet(seen) {
                done = target;
                break;
            }
            done += 1;
            self.release(done);
            self.tick_clocks(done);
            self.deliver(done);
            let changes = self.circuit.step();
            if !self.receivers.is_empty() {
                for c in changes.iter().filter(|c| self.receivers.contains(&c.cell)) {
                    self.trace.changes.push((done, c.cell, c.old));
                    if self.shown.get(&c.cell).is_some_and(|s| s.loaded) {
                        signals.push(*c);
                    }
                }
            }
            self.run_chips();
            self.sample_ports(done, &mut ports);
            if done % LOOK_STEPS == 0 {
                self.note_activity();
                if seen {
                    self.look(&mut writes);
                }
            }
        }
        self.done = Some(done);
        Output {
            writes: writes.into_iter().collect(),
            signals,
            ports,
        }
    }

    /// 从哪一步接着推进。第一次推进和时间倒退时对准 `target`，按着的按钮剩余时间不变。
    fn align(&mut self, target: u64) -> u64 {
        let done = self.done.unwrap_or(0);
        if self.done.is_some() && done <= target {
            return done;
        }
        for until in self.buttons.values_mut() {
            *until = until.saturating_sub(done) + target;
        }
        target
    }

    /// 再推进多少步都不会有变化。
    fn is_quiet(&self, seen: bool) -> bool {
        (self.queue.is_empty() || !seen)
            && self.buttons.is_empty()
            && self.clocks.is_empty()
            && self.links.is_quiet()
            && self.chips.is_quiet()
            && !self.circuit.has_activity()
            && self.circuit.is_idle()
    }
}
