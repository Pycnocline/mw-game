//! 机器窗口的只读内容：状态、进度、能耗、输入输出槽，发电机另有出力与油箱。
//!
//! 单机界面与联机查询（`MWF1`）共用同一份数据：宿主只把它画出来。物品用稳定物品键而不是
//! 工厂内部编号，所以客户端的物品表与服务端不同也能显示。编码为规范小端，版本字节在前，
//! 解码拒绝截断与多余字节。

use crate::FactoryState;
use mw_machine::{Block, MachineView, Status};
use mw_power::{TermStatus, Wait};
use mw_world::BlockPos;

/// 状态大类：运转、停摆（电网没给够）、闲置（没活干）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    /// 正在生产。
    Running,
    /// 有批次但电网没给够，原因见 [`MachineWindow::reason`]。
    Paused,
    /// 没有批次可做，原因见 [`MachineWindow::reason`]。
    Idle,
}

/// 机器窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineWindow {
    /// 工厂域修订，窗口命令的 `expect_rev` 用它。
    pub rev: u64,
    /// 状态大类。
    pub state: WindowState,
    /// 原因编码：停摆时 1 过压、2 档位不符、3 无供电、4 电量不足、5 端口限流、6 线路过载；
    /// 闲置时 1 无订单、2 档位太低、3 缺输入、4 输出满、5 槽位忙、6 缺流体、7 流体满；0 为无。
    pub reason: u8,
    /// 原因涉及的物品键（缺输入、输出满时），否则空。
    pub reason_item: String,
    /// 最靠前批次的进度与总时长（毫秒），没有批次为 `(0, 0)`。
    pub progress: (u64, u64),
    /// 已耗能量（毫单位）。
    pub energy: u64,
    /// 输入槽内容：物品键与件数。
    pub inputs: Vec<(String, u32)>,
    /// 输出槽内容：物品键与件数。
    pub outputs: Vec<(String, u32)>,
    /// 机器是发电机时的出力与油箱。
    pub generator: Option<GeneratorWindow>,
}

/// 发电机一侧的窗口内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorWindow {
    /// 当前出力与最大出力。
    pub output: (u64, u64),
    /// 免费电源（日光、风）没有油箱。
    pub free: bool,
    /// 油箱现量与容量（毫单位）。
    pub fuel: (u64, u64),
    /// 可接受的燃料：物品键与每件能量。
    pub fuel_items: Vec<(String, u64)>,
}

const VERSION: u8 = 1;

fn wait_code(w: Wait) -> u8 {
    match w {
        Wait::None => 0,
        Wait::Status(TermStatus::Overvoltage) => 1,
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => 2,
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => 3,
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => 4,
        Wait::PortLimit => 5,
        Wait::Link(_) => 6,
    }
}

impl FactoryState {
    /// 某位置机器（或发电机）的窗口内容；那里什么都没有为 `None`。`rev` 由宿主传入。
    pub fn machine_window(&self, pos: BlockPos, rev: u64) -> Option<MachineWindow> {
        let ind = &self.industry;
        let name = |id: u32| {
            let items = ind.items();
            ((id as usize) < items.len()).then(|| items.get(mw_items::ItemId(id)).key.clone())
        };
        let stacks = |v: Vec<(u32, u32)>| -> Vec<(String, u32)> {
            v.into_iter()
                .filter_map(|(id, n)| Some((name(id)?, n)))
                .collect()
        };
        let generator = ind.generator_status(pos).map(|g| GeneratorWindow {
            output: (g.output, g.max_output),
            free: g.free,
            fuel: (g.fuel, g.fuel_cap),
            fuel_items: g
                .fuel_items
                .iter()
                .filter_map(|(id, e)| Some((name(*id)?, *e)))
                .collect(),
        });
        let machine = ind.read_machine(pos, |m| {
            let (state, reason, item) = match m.status() {
                Status::Running => (WindowState::Running, 0, None),
                Status::Paused(w) => (WindowState::Paused, wait_code(w), None),
                Status::Idle(b) => {
                    let (code, item) = match b {
                        Block::NoOrder => (1, None),
                        Block::TierTooLow => (2, None),
                        Block::MissingInput(i) => (3, Some(i)),
                        Block::OutputFull(i) => (4, Some(i)),
                        Block::SlotsBusy => (5, None),
                        Block::MissingFluid(_) => (6, None),
                        Block::FluidFull(_) => (7, None),
                    };
                    (WindowState::Idle, code, item)
                }
            };
            let progress = m
                .batches()
                .first()
                .map_or((0, 0), |b| (b.progress_ms, b.duration_ms));
            (
                state,
                reason,
                item.and_then(name).unwrap_or_default(),
                progress,
                m.energy_used(),
                stacks(m.input.items()),
                stacks(m.output.items()),
            )
        });
        if machine.is_none() && generator.is_none() {
            return None;
        }
        let (state, reason, reason_item, progress, energy, inputs, outputs) = machine.unwrap_or((
            WindowState::Idle,
            0,
            String::new(),
            (0, 0),
            0,
            vec![],
            vec![],
        ));
        Some(MachineWindow {
            rev,
            state,
            reason,
            reason_item,
            progress,
            energy,
            inputs,
            outputs,
            generator,
        })
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

fn put_stacks<T: Copy>(out: &mut Vec<u8>, v: &[(String, T)], put: fn(&mut Vec<u8>, T)) {
    out.extend((v.len() as u16).to_le_bytes());
    for (k, n) in v {
        put_str(out, k);
        put(out, *n);
    }
}

impl MachineWindow {
    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION, self.state as u8, self.reason];
        out.extend(self.rev.to_le_bytes());
        put_str(&mut out, &self.reason_item);
        out.extend(self.progress.0.to_le_bytes());
        out.extend(self.progress.1.to_le_bytes());
        out.extend(self.energy.to_le_bytes());
        put_stacks(&mut out, &self.inputs, |o, n| o.extend(n.to_le_bytes()));
        put_stacks(&mut out, &self.outputs, |o, n| o.extend(n.to_le_bytes()));
        match &self.generator {
            None => out.push(0),
            Some(g) => {
                out.push(1 + u8::from(g.free));
                for v in [g.output.0, g.output.1, g.fuel.0, g.fuel.1] {
                    out.extend(v.to_le_bytes());
                }
                put_stacks(&mut out, &g.fuel_items, |o, n| o.extend(n.to_le_bytes()));
            }
        }
        out
    }

    /// 解码并拒绝截断、未知版本与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        if r.u8()? != VERSION {
            return Err("不支持的机器窗口版本".into());
        }
        let state = match r.u8()? {
            0 => WindowState::Running,
            1 => WindowState::Paused,
            2 => WindowState::Idle,
            _ => return Err("未知的窗口状态".into()),
        };
        let reason = r.u8()?;
        let rev = r.u64()?;
        let reason_item = r.str()?;
        let progress = (r.u64()?, r.u64()?);
        let energy = r.u64()?;
        let inputs = r.stacks(Reader::u32)?;
        let outputs = r.stacks(Reader::u32)?;
        let generator = match r.u8()? {
            0 => None,
            kind @ (1 | 2) => Some(GeneratorWindow {
                free: kind == 2,
                output: (r.u64()?, r.u64()?),
                fuel: (r.u64()?, r.u64()?),
                fuel_items: r.stacks(Reader::u64)?,
            }),
            _ => return Err("未知的发电机标记".into()),
        };
        if !r.0.is_empty() {
            return Err("机器窗口有多余数据".into());
        }
        Ok(Self {
            rev,
            state,
            reason,
            reason_item,
            progress,
            energy,
            inputs,
            outputs,
            generator,
        })
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let (head, rest) = self.0.split_at_checked(n).ok_or("机器窗口被截断")?;
        self.0 = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = usize::from(self.u16()?);
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "物品键不是文本".into())
    }
    fn stacks<T>(
        &mut self,
        num: fn(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<(String, T)>, String> {
        let n = usize::from(self.u16()?);
        let mut v = Vec::with_capacity(n.min(self.0.len()));
        for _ in 0..n {
            v.push((self.str()?, num(self)?));
        }
        Ok(v)
    }
}
