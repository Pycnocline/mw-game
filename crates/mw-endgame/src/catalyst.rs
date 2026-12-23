//! 催化熔炉与催化液循环（终局 03）。
//!
//! 每批耗催化液，完工产出残液，再生槽把残液 1:1 还原为催化液。体积一律按毫升记账，
//! 再生槽每台每秒 100 毫升，即每 10 毫秒回 1 毫升。残液走输出保护：罐里（含在制批次
//! 将产出的残液）放不下就不开新批。催化液的种类与等级由调用方按配方选定，本类型只管
//! 一种催化液；超频只改配方时长，与本模式相互独立。

/// 每台再生槽每毫秒推进的毫升数的分母：10 毫秒 1 毫升。
const MS_PER_ML: u64 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// 常规：1,000 毫升催化液，返还 900，配方功率，结构并行。
    #[default]
    Normal,
    /// 汇聚拉满：600 毫升，返还 570，功率与并行翻倍。需要汇聚阵列。
    Converge,
    /// 按汇聚度（千分之几）在常规与拉满之间按比例取值。需要汇聚阵列。
    Focus(u16),
}

impl Mode {
    /// 汇聚度，千分之几。
    pub fn permille(self) -> u64 {
        match self {
            Mode::Normal => 0,
            Mode::Converge => 1_000,
            Mode::Focus(p) => u64::from(p.min(1_000)),
        }
    }

    pub fn cost_ml(self) -> u64 {
        1_000 - 400 * self.permille() / 1_000
    }

    pub fn residue_ml(self) -> u64 {
        900 - 330 * self.permille() / 1_000
    }

    /// 每批净损耗（毫升）。
    pub fn net_loss_ml(self) -> u64 {
        self.cost_ml() - self.residue_ml()
    }
}

/// 不能开新批的原因，订单直接显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// 催化液不足，缺几毫升。
    Catalyst { missing_ml: u64 },
    /// 残液罐空间不足，缺几毫升。
    ResidueSpace { missing_ml: u64 },
}

/// 在制批次：剩余毫秒与开工时锁定的残液量。
type Run = (u32, u64);

#[derive(Clone, Debug)]
pub struct Forge {
    pub mode: Mode,
    /// 结构并行（汇聚模式再乘 2）。
    pub parallel: u32,
    /// 汇聚阵列是否已装；没装时不能切到汇聚。
    pub converge_array: bool,
    /// 省液：每批催化液与残液都少一成。
    pub thrift: bool,
    pub regen_units: u32,
    pub catalyst_ml: u64,
    pub residue_ml: u64,
    pub residue_cap_ml: u64,
    /// 每批时长，毫秒（已含超频）。
    pub batch_ms: u32,
    /// 还没开工的批数。
    pub waiting: u32,
    /// 在制批次：剩余毫秒与开工时锁定的残液量。
    running: Vec<Run>,
    /// 再生槽已累计的毫秒（不足 10 毫秒的部分）。
    regen_acc: u64,
    pub clock_ms: u64,
    /// 每批开工的时刻，毫秒。
    pub starts: Vec<u64>,
    pub done: u32,
    /// 累计新消耗的催化液净量，毫升。
    pub consumed_ml: u64,
}

impl Forge {
    pub fn new(parallel: u32, regen_units: u32, catalyst_ml: u64, residue_cap_ml: u64) -> Self {
        Self {
            mode: Mode::Normal,
            parallel,
            converge_array: false,
            thrift: false,
            regen_units,
            catalyst_ml,
            residue_ml: 0,
            residue_cap_ml,
            batch_ms: 20_000,
            waiting: 0,
            running: Vec::new(),
            regen_acc: 0,
            clock_ms: 0,
            starts: Vec::new(),
            done: 0,
            consumed_ml: 0,
        }
    }

    /// 切换模式。模式在开工时锁定，所以有在制批次时拒绝；没装汇聚阵列时不能切汇聚。
    pub fn set_mode(&mut self, mode: Mode) -> bool {
        if !self.running.is_empty() || (mode.permille() > 0 && !self.converge_array) {
            return false;
        }
        self.mode = mode;
        true
    }

    pub fn cap(&self) -> usize {
        (u64::from(self.parallel) * (1_000 + self.mode.permille()) / 1_000) as usize
    }

    /// 按现在的模式开一批要的催化液与返还的残液，毫升。
    pub fn batch_ml(&self) -> (u64, u64) {
        let tenths = if self.thrift { 9 } else { 10 };
        (
            self.mode.cost_ml() * tenths / 10,
            self.mode.residue_ml() * tenths / 10,
        )
    }

    pub fn in_flight(&self) -> usize {
        self.running.len()
    }

    /// 下一批现在能不能开。
    pub fn blocked(&self) -> Option<Blocked> {
        let (cost, residue) = self.batch_ml();
        if self.catalyst_ml < cost {
            return Some(Blocked::Catalyst {
                missing_ml: cost - self.catalyst_ml,
            });
        }
        let reserved: u64 = self.running.iter().map(|r| r.1).sum();
        let free = self
            .residue_cap_ml
            .saturating_sub(self.residue_ml + reserved);
        (free < residue).then(|| Blocked::ResidueSpace {
            missing_ml: residue - free,
        })
    }

    fn fill(&mut self) {
        while self.waiting > 0 && self.running.len() < self.cap() && self.blocked().is_none() {
            self.waiting -= 1;
            let (cost, residue) = self.batch_ml();
            self.catalyst_ml -= cost;
            self.consumed_ml += cost;
            self.running.push((self.batch_ms, residue));
            self.starts.push(self.clock_ms);
        }
    }

    /// 再生槽跑 `ms` 毫秒；残液不够时多余的时间作废。
    fn regen(&mut self, ms: u64) {
        let total = self.regen_acc + ms * self.regen_units as u64;
        let ml = (total / MS_PER_ML).min(self.residue_ml);
        self.residue_ml -= ml;
        self.catalyst_ml += ml;
        self.regen_acc = if ml == total / MS_PER_ML {
            total % MS_PER_ML
        } else {
            0
        };
    }

    /// 催化液要多久才够下一批（再生跟得上时）。
    fn ms_until_enough(&self) -> Option<u64> {
        let need = self.batch_ml().0.checked_sub(self.catalyst_ml)?;
        if self.regen_units == 0 || self.residue_ml < need {
            return None;
        }
        let units = self.regen_units as u64;
        Some((need * MS_PER_ML - self.regen_acc).div_ceil(units))
    }

    /// 距下一个会改变状态的时刻（批次完工、催化液够用）还有多少毫秒。
    pub fn next_event_ms(&self) -> Option<u64> {
        let mut ev = self.running.iter().map(|r| r.0 as u64).min();
        if self.waiting > 0 && self.running.len() < self.cap() {
            if let (Some(Blocked::Catalyst { .. }), Some(t)) =
                (self.blocked(), self.ms_until_enough())
            {
                ev = Some(ev.map_or(t.max(1), |e| e.min(t.max(1))));
            }
        }
        ev
    }

    /// 推进 `dt_ms` 毫秒，在批次完工、催化液够用这些时刻精确切段。
    pub fn advance(&mut self, mut dt_ms: u64) {
        self.fill();
        while dt_ms > 0 {
            let step = self.next_event_ms().map_or(dt_ms, |n| n.min(dt_ms));
            self.regen(step);
            self.clock_ms += step;
            dt_ms -= step;
            for r in self.running.iter_mut() {
                r.0 -= step as u32;
            }
            let (fin, rest): (Vec<Run>, Vec<Run>) =
                self.running.iter().copied().partition(|r| r.0 == 0);
            self.residue_ml += fin.iter().map(|r| r.1).sum::<u64>();
            self.done += fin.len() as u32;
            self.running = rest;
            self.fill();
        }
    }

    /// 订单预览：以当前状态向前模拟到所有批次开工，返回每批开工时刻比无阻碍时晚多少毫秒
    /// （只列晚了的），以及全部批次完工的时刻。再生跟不上时第几批将等待一目了然。
    pub fn preview(&self, batches: u32) -> Preview {
        let mut f = self.clone();
        f.starts.clear();
        f.waiting = batches;
        let origin = f.clock_ms;
        let cap = f.cap() as u64;
        f.fill();
        while f.waiting > 0 || !f.running.is_empty() {
            // 没有后续事件说明卡死（例如残液罐永远放不下），预览到此为止。
            let Some(t) = f.next_event_ms() else { break };
            f.advance(t);
        }
        let waits = f
            .starts
            .iter()
            .enumerate()
            .filter_map(|(i, &s)| {
                let ideal = origin + (i as u64 / cap) * f.batch_ms as u64;
                (s > ideal).then_some((i as u32 + 1, s - ideal))
            })
            .collect();
        Preview {
            waits,
            finish_ms: f.clock_ms - origin,
        }
    }
}

/// 可存档的熔炉状态（不含结构参数：并行、再生槽数、罐容、批时长由结构重建）。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Saved {
    pub mode: Mode,
    pub catalyst_ml: u64,
    pub residue_ml: u64,
    pub waiting: u32,
    pub running: Vec<(u32, u64)>,
    pub regen_acc: u64,
    pub clock_ms: u64,
    pub done: u32,
    pub consumed_ml: u64,
}

impl Forge {
    pub fn save(&self) -> Saved {
        Saved {
            mode: self.mode,
            catalyst_ml: self.catalyst_ml,
            residue_ml: self.residue_ml,
            waiting: self.waiting,
            running: self.running.clone(),
            regen_acc: self.regen_acc,
            clock_ms: self.clock_ms,
            done: self.done,
            consumed_ml: self.consumed_ml,
        }
    }

    pub fn load(&mut self, s: &Saved) {
        self.mode = s.mode;
        self.catalyst_ml = s.catalyst_ml;
        self.residue_ml = s.residue_ml;
        self.waiting = s.waiting;
        self.running = s.running.clone();
        self.regen_acc = s.regen_acc;
        self.clock_ms = s.clock_ms;
        self.done = s.done;
        self.consumed_ml = s.consumed_ml;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// （第几批，将等待毫秒）。
    pub waits: Vec<(u32, u64)>,
    pub finish_ms: u64,
}
