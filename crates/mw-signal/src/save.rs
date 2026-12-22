//! 存档字节：全部件、当前输出与延时中的变化。读回后逐步推进的结果与不存档时相同。
//!
//! 小端。顺序只由坐标决定，与摆放先后和内部编号无关，所以同一状态的字节唯一。

use crate::cells::Slot;
use crate::port::OPEN;
use crate::{Cell, Circuit, Dir, Edit, Op, Part, Pending, MAX_DELAY, MAX_LEVEL};

const VERSION: u8 = 2;

struct Input<'a>(&'a [u8]);

impl Input<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self
            .0
            .split_first_chunk::<N>()
            .ok_or("信号电路存档不完整")?;
        self.0 = rest;
        Ok(*head)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }

    fn level(&mut self) -> Result<u8, String> {
        match self.u8()? {
            v if v <= MAX_LEVEL => Ok(v),
            v => Err(format!("信号强度越界：{v}")),
        }
    }

    /// 端口六个输出面与六个输入面的强度，只有输入面可以是“没接”。
    fn port_levels(&mut self, ins: u8) -> Result<[[u8; 6]; 2], String> {
        let mut out = [[0; 6]; 2];
        for (side, levels) in out.iter_mut().enumerate() {
            for (f, level) in levels.iter_mut().enumerate() {
                *level = self.u8()?;
                let open = side == 1 && ins & (1 << f) != 0 && *level == OPEN;
                if *level > MAX_LEVEL && !open {
                    return Err(format!("端口强度越界：{level}"));
                }
            }
        }
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    fn cell(&mut self) -> Result<Cell, String> {
        let mut c = [0; 3];
        for v in &mut c {
            *v = i32::from_le_bytes(self.take()?);
        }
        Ok(c)
    }
}

fn put_cell(out: &mut Vec<u8>, c: Cell) {
    for v in c {
        out.extend(v.to_le_bytes());
    }
}

impl Circuit {
    /// 编码整套电路。先让攒着的摆放生效，对之后的推进没有影响。
    pub fn save(&mut self) -> Vec<u8> {
        self.leave_sweep();
        self.settle();
        let parts = self.parts();
        let mut out = Vec::with_capacity(16 + parts.len() * 18);
        out.push(VERSION);
        out.extend(self.now.to_le_bytes());
        out.extend((parts.len() as u32).to_le_bytes());
        for (cell, part) in parts {
            put_cell(&mut out, cell);
            match part {
                Part::Wire { color } => out.extend([0, color]),
                Part::Source => out.extend([1, self.level(cell)]),
                Part::Sink => out.extend([2, self.level(cell)]),
                Part::Port { outs, ins } => {
                    let Slot::Port(p) = self.cells.get(cell) else {
                        unreachable!("端口件必在端口格上")
                    };
                    out.extend([4, outs, ins]);
                    out.extend(self.port_levels(p).as_flattened());
                }
                Part::Gate { op, dir, delay } => {
                    let d = self.driver_at(cell).map_or(0, |d| d as usize);
                    let (level, goal) = (self.level(cell), self.drivers.goal[d]);
                    out.extend([3, op as u8, dir as u8, delay, level, goal]);
                }
            }
        }
        let mut waiting: Vec<(u8, Cell, u8)> = Vec::new();
        for ahead in 0..self.wheel.len() as u64 {
            let slot = (self.now + ahead) % self.wheel.len() as u64;
            for p in &self.wheel[slot as usize] {
                if self.drivers.gen[p.driver as usize] == p.gen {
                    let cell = self.drivers.cell[p.driver as usize];
                    waiting.push((ahead as u8, cell, p.level));
                }
            }
        }
        waiting.sort_unstable();
        out.extend((waiting.len() as u32).to_le_bytes());
        for (ahead, cell, level) in waiting {
            out.push(ahead);
            put_cell(&mut out, cell);
            out.push(level);
        }
        out
    }

    /// 从 [`Circuit::save`] 的字节还原。
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Input(bytes);
        let version = r.u8()?;
        // 第 1 版没有端口，其余相同。
        if !(1..=VERSION).contains(&version) {
            return Err(format!("不支持的信号电路存档版本 {version}"));
        }
        let mut me = Self {
            now: u64::from_le_bytes(r.take()?),
            ..Self::default()
        };
        if me.now > u64::MAX / 2 {
            return Err("信号电路的步数超出范围".into());
        }
        let mut levels: Vec<(Cell, u8, u8)> = Vec::new();
        let mut ports: Vec<(Cell, [[u8; 6]; 2])> = Vec::new();
        for _ in 0..r.u32()? {
            let cell = r.cell()?;
            let part = match r.u8()? {
                0 => Part::Wire { color: r.u8()? },
                kind @ (1 | 2) => {
                    let level = r.level()?;
                    levels.push((cell, level, level));
                    if kind == 1 {
                        Part::Source
                    } else {
                        Part::Sink
                    }
                }
                3 => {
                    let op = Op::ALL.get(r.u8()? as usize).ok_or("未知的元件运算")?;
                    let dir = Dir::ALL.get(r.u8()? as usize).ok_or("未知的元件朝向")?;
                    let delay = r.u8()?;
                    levels.push((cell, r.level()?, r.level()?));
                    let (op, dir) = (*op, *dir);
                    Part::Gate { op, dir, delay }
                }
                4 => {
                    let (outs, ins) = (r.u8()?, r.u8()?);
                    ports.push((cell, r.port_levels(ins)?));
                    Part::Port { outs, ins }
                }
                kind => return Err(format!("未知的信号件种类 {kind}")),
            };
            if me
                .edits
                .insert(
                    cell,
                    Edit {
                        part: Some(part),
                        anew: true,
                    },
                )
                .is_some()
            {
                return Err("信号电路存档里有重复的格子".into());
            }
        }
        me.settle();
        for (cell, level, goal) in levels {
            if let Some(d) = me.driver_at(cell) {
                me.drive(d, level);
                me.drivers.goal[d as usize] = goal;
            } else if let Slot::Sink(s) = me.cells.get(cell) {
                me.sinks.level[s as usize] = level;
            }
        }
        for (cell, levels) in ports {
            if let Slot::Port(p) = me.cells.get(cell) {
                me.restore_port(p, levels);
            }
        }
        me.wheel = vec![Vec::new(); MAX_DELAY as usize + 1];
        for _ in 0..r.u32()? {
            let ahead = r.u8()?;
            let cell = r.cell()?;
            let level = r.level()?;
            let driver = me.driver_at(cell).ok_or("延时中的变化没有对应元件")?;
            if ahead > MAX_DELAY {
                return Err("延时超出上限".into());
            }
            let slot = (me.now + u64::from(ahead)) % me.wheel.len() as u64;
            let gen = me.drivers.gen[driver as usize];
            me.wheel[slot as usize].push(Pending { driver, gen, level });
        }
        if !r.0.is_empty() {
            return Err("信号电路存档有多余字节".into());
        }
        me.refresh_nets();
        Ok(me)
    }
}
