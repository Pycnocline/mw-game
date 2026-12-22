//! 芯片：把一块摆好的电路编译成紧凑的数组，同一张图纸可以有很多份各自运行的副本。
//!
//! 逐步结果与把同样的件摆进 [`Circuit`] 完全相同。图纸里的信号源是输入脚，受控端是输出脚，
//! 都按坐标升序编号。没有动静的芯片不再计算，直到输入变化。

use crate::cells::Slot;
use crate::{driver_ref, net_ref, Cell, Circuit, Op, Part, MAX_DELAY, MAX_LEVEL, NONE};
use std::ops::Range;
use std::sync::Arc;

/// 连续这么多步没有元件改主意，延时里就只剩同样的值，之后不会再变。
const SETTLED: u8 = MAX_DELAY + 1;

/// 一张编译好的图纸。
///
/// 读数的下标：0 恒为 0，随后是输入脚、元件，最后是有多个驱动的网。只有一个驱动的网直接用那个驱动的下标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Design {
    parts: Vec<(Cell, Part)>,
    inputs: usize,
    /// 同一种运算的元件排在一起，各占一段。
    runs: Vec<(Op, Range<usize>)>,
    delay: Vec<u8>,
    /// 各元件的后、左、右输入。
    wiring: Vec<[u32; 3]>,
    /// 多驱动的网：各自在 `drivers` 里的一段。
    joins: Vec<Range<usize>>,
    drivers: Vec<u32>,
    /// 各输出脚的六个面。
    outputs: Vec<[u32; 6]>,
}

impl Design {
    /// 编译。件的先后不影响结果；有重复的格、或含有端口件时报错。
    pub fn compile(parts: &[(Cell, Part)]) -> Result<Self, String> {
        let mut parts = parts.to_vec();
        parts.sort_unstable_by_key(|p| p.0);
        if parts.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err("图纸里有重复的格子".into());
        }
        let mut c = Circuit::new();
        for &(cell, part) in &parts {
            if matches!(part, Part::Port { .. }) {
                return Err("图纸里不能有机器或别的芯片".into());
            }
            c.place(cell, Some(part));
        }
        c.settle();

        let at = |cell| c.driver_at(cell).map_or(0, |d| d as usize);
        let mut order: Vec<usize> = Vec::new();
        let mut gates: Vec<(Op, u8, Cell)> = Vec::new();
        for &(cell, part) in &parts {
            match part {
                Part::Source => order.push(at(cell)),
                Part::Gate { op, .. } => gates.push((op, c.drivers.delay[at(cell)], cell)),
                _ => {}
            }
        }
        let inputs = order.len();
        gates.sort_by_key(|g| g.0 as u8);
        order.extend(gates.iter().map(|g| at(g.2)));

        // 从电路核心的编号换到图纸的下标。
        let mut index = vec![0u32; c.value.len()];
        let mut feeders: Vec<Vec<u32>> = vec![Vec::new(); c.nets.len()];
        for (i, &d) in order.iter().enumerate() {
            index[driver_ref(d as u32) as usize] = i as u32 + 1;
            for net in c.drivers.feeds[d] {
                if net != NONE {
                    feeders[net as usize].push(i as u32 + 1);
                }
            }
        }
        let (mut joins, mut drivers) = (Vec::new(), Vec::new());
        for (net, mut by) in feeders.into_iter().enumerate() {
            by.sort_unstable();
            by.dedup();
            index[net_ref(net as u32) as usize] = match by[..] {
                [] => 0,
                [one] => one,
                _ => {
                    let from = drivers.len();
                    drivers.extend(by);
                    joins.push(from..drivers.len());
                    (order.len() + joins.len()) as u32
                }
            };
        }
        let mut runs: Vec<(Op, Range<usize>)> = Vec::new();
        for (i, g) in gates.iter().enumerate() {
            match runs.last_mut() {
                Some((op, range)) if *op == g.0 => range.end = i + 1,
                _ => runs.push((g.0, i..i + 1)),
            }
        }
        let outputs = parts
            .iter()
            .filter_map(|&(cell, _)| match c.cells.get(cell) {
                Slot::Sink(s) => Some(c.sinks.input[s as usize].map(|r| index[r as usize])),
                _ => None,
            });
        Ok(Self {
            inputs,
            runs,
            delay: gates.iter().map(|g| g.1).collect(),
            wiring: order[inputs..]
                .iter()
                .map(|&d| c.drivers.input[d].map(|r| index[r as usize]))
                .collect(),
            joins,
            drivers,
            outputs: outputs.collect(),
            parts,
        })
    }

    /// 图纸上的件，按坐标升序。
    pub fn parts(&self) -> &[(Cell, Part)] {
        &self.parts
    }

    /// 输入脚数。
    pub fn inputs(&self) -> usize {
        self.inputs
    }

    /// 输出脚数。
    pub fn outputs(&self) -> usize {
        self.outputs.len()
    }

    /// 元件数。
    pub fn gates(&self) -> usize {
        self.delay.len()
    }
}

/// 一份运行中的芯片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    design: Arc<Design>,
    value: Vec<u8>,
    goal: Vec<u8>,
    /// 延时队列，每四位是一步后的输出，低位在前。
    pipe: Vec<u32>,
    /// 已经连续多少步没有元件改主意。
    still: u8,
}

/// 算一段同种元件，返回有没有元件改主意。
#[inline(always)]
fn sweep(
    value: &[u8],
    wiring: &[[u32; 3]],
    delay: &[u8],
    goal: &mut [u8],
    pipe: &mut [u32],
    eval: impl Fn(u8, u8, u8, u8) -> u8,
) -> bool {
    let mut moved = 0;
    let state = goal.iter_mut().zip(pipe);
    for ((input, delay), (goal, pipe)) in wiring.iter().zip(delay).zip(state) {
        let [a, l, r] = input.map(|r| value[r as usize]);
        let level = eval(a, l, r, *goal);
        moved |= level ^ *goal;
        *goal = level;
        *pipe = (*pipe >> 4) | (u32::from(level) << (4 * (delay - 1)));
    }
    moved != 0
}

impl Chip {
    /// 按图纸新做一份，全部强度为 0。
    pub fn new(design: Arc<Design>) -> Self {
        let gates = design.gates();
        Self {
            value: vec![0; 1 + design.inputs + gates + design.joins.len()],
            goal: vec![0; gates],
            pipe: vec![0; gates],
            still: 0,
            design,
        }
    }

    /// 图纸。
    pub fn design(&self) -> &Arc<Design> {
        &self.design
    }

    /// 设置一个输入脚的强度，超过上限按上限算，下一步起生效。没有这个脚时不起作用。
    pub fn set_input(&mut self, pin: usize, level: u8) {
        if pin >= self.design.inputs {
            return;
        }
        let level = level.min(MAX_LEVEL);
        if std::mem::replace(&mut self.value[pin + 1], level) != level {
            self.still = 0;
        }
    }

    /// 一个输出脚的强度，没有这个脚时为 0。
    pub fn output(&self, pin: usize) -> u8 {
        let faces = self.design.outputs.get(pin).copied().unwrap_or_default();
        faces
            .map(|r| self.value[r as usize])
            .into_iter()
            .fold(0, u8::max)
    }

    /// 输入不变的话，再推进多少步都一样。
    pub fn is_idle(&self) -> bool {
        self.still >= SETTLED
    }

    /// 推进 `steps` 步，返回实际算了几步。
    pub fn run(&mut self, steps: u32) -> u32 {
        for done in 0..steps {
            if self.is_idle() {
                return done;
            }
            self.step();
        }
        steps
    }

    fn step(&mut self) {
        let d = &*self.design;
        let first = 1 + d.inputs;
        let (fixed, joined) = self.value.split_at_mut(first + d.gates());
        for (v, p) in fixed[first..].iter_mut().zip(&self.pipe) {
            *v = *p as u8 & 15;
        }
        for (v, range) in joined.iter_mut().zip(&d.joins) {
            let by = &d.drivers[range.clone()];
            *v = by.iter().fold(0, |m, &r| m.max(fixed[r as usize]));
        }
        let mut moved = false;
        for (op, range) in &d.runs {
            let at = range.clone();
            let (value, wiring, delay) = (&self.value, &d.wiring[at.clone()], &d.delay[at.clone()]);
            let (goal, pipe) = (&mut self.goal[at.clone()], &mut self.pipe[at]);
            // 每种运算各编译一份循环，不必逐个元件判断种类。
            macro_rules! sweep {
                ($($op:ident),*) => { match op {
                    $(Op::$op => sweep(value, wiring, delay, goal, pipe, |a, l, r, h| Op::$op.eval(a, l, r, h)),)*
                } };
            }
            moved |= sweep!(Pass, Not, And, Xor, Compare, Subtract, Latch);
        }
        self.still = if moved { 0 } else { self.still + 1 };
    }

    /// 编码运行状态，不含图纸。
    pub fn save(&self) -> Vec<u8> {
        let first = 1 + self.design.inputs;
        let mut out = vec![self.still];
        out.extend(&self.value[1..first]);
        for (i, goal) in self.goal.iter().enumerate() {
            out.push((self.value[first + i] << 4) | goal);
            out.extend(self.pipe[i].to_le_bytes());
        }
        out
    }

    /// 按同一张图纸还原 [`Chip::save`] 的状态。
    pub fn load(design: Arc<Design>, bytes: &[u8]) -> Result<Self, String> {
        let mut me = Self::new(design);
        let (inputs, gates) = (me.design.inputs, me.design.gates());
        if bytes.len() != 1 + inputs + gates * 5 || bytes[0] > SETTLED {
            return Err("芯片状态与图纸对不上".into());
        }
        me.still = bytes[0];
        let (levels, rest) = bytes[1..].split_at(inputs);
        if levels.iter().any(|&v| v > MAX_LEVEL) {
            return Err("芯片输入强度越界".into());
        }
        me.value[1..=inputs].copy_from_slice(levels);
        for (i, b) in rest.chunks_exact(5).enumerate() {
            me.value[1 + inputs + i] = b[0] >> 4;
            me.goal[i] = b[0] & 15;
            me.pipe[i] = u32::from_le_bytes([b[1], b[2], b[3], b[4]]);
            let bits = 4 * u32::from(me.design.delay[i]);
            if me.pipe[i].checked_shr(bits).unwrap_or(0) != 0 {
                return Err("芯片延时超出上限".into());
            }
        }
        let fixed = 1 + inputs + gates;
        for (k, range) in me.design.joins.iter().enumerate() {
            let by = &me.design.drivers[range.clone()];
            me.value[fixed + k] = by.iter().fold(0, |m, &r| m.max(me.value[r as usize]));
        }
        Ok(me)
    }
}
